use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result, ensure};
use prost::Message;
use tokio::{
    sync::{mpsc, watch},
    time::{Instant, sleep, timeout},
};
use tokio_stream::wrappers::ReceiverStream;
use tonic::{
    Request,
    client::Grpc,
    codec::ProstCodec,
    metadata::{Ascii, MetadataValue},
    transport::{ClientTlsConfig, Endpoint},
};
use tracing::{info, warn};

use crate::config::YellowstoneSettings;

// Wire subset of geyser.proto for the slot subscription and its keepalive.
#[derive(Clone, Message)]
struct Subscription {
    #[prost(map = "string, message", tag = "2")]
    slots: HashMap<String, SlotFilter>,
    #[prost(int32, optional, tag = "6")]
    commitment: Option<i32>,
    #[prost(message, optional, tag = "9")]
    ping: Option<Ping>,
}

#[derive(Clone, Message, PartialEq)]
struct SlotFilter {
    #[prost(bool, optional, tag = "1")]
    filter_by_commitment: Option<bool>,
}

#[derive(Clone, Message)]
struct Ping {
    #[prost(int32, tag = "1")]
    id: i32,
}

#[derive(Clone, Message)]
struct Update {
    #[prost(message, optional, tag = "3")]
    slot: Option<Slot>,
    #[prost(message, optional, tag = "6")]
    ping: Option<ServerPing>,
}

#[derive(Clone, Message)]
struct Slot {
    #[prost(uint64, tag = "1")]
    number: u64,
    #[prost(int32, tag = "3")]
    status: i32,
}

#[derive(Clone, Message)]
struct ServerPing {}

pub struct SlotFeed {
    endpoint: Endpoint,
    token: MetadataValue<Ascii>,
}

impl SlotFeed {
    pub fn new(settings: &YellowstoneSettings) -> Result<Self> {
        let url =
            reqwest::Url::parse(&settings.endpoint).context("invalid Yellowstone endpoint")?;
        ensure!(
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.path() == "/"
                && url.query().is_none()
                && url.fragment().is_none(),
            "Yellowstone endpoint must be a bare HTTPS origin"
        );
        ensure!(
            !settings.x_token.trim().is_empty(),
            "yellowstone.x_token is required"
        );
        let mut token: MetadataValue<Ascii> = settings
            .x_token
            .parse()
            .context("invalid Yellowstone x-token")?;
        token.set_sensitive(true);
        let endpoint = Endpoint::from_shared(url.to_string())?
            .connect_timeout(Duration::from_secs(10))
            .tls_config(ClientTlsConfig::new().with_webpki_roots())?;
        Ok(Self { endpoint, token })
    }

    pub async fn run(self, slots: watch::Sender<Option<(u64, Instant)>>) {
        let mut delay = Duration::from_secs(1);
        while !slots.is_closed() {
            let result = self.subscribe(&slots, &mut delay).await;
            slots.send_replace(None);
            if let Err(error) = result {
                warn!(%error, "Yellowstone stream disconnected");
            }
            sleep(delay).await;
            delay = (delay * 2).min(Duration::from_secs(30));
        }
    }

    async fn subscribe(
        &self,
        slots: &watch::Sender<Option<(u64, Instant)>>,
        delay: &mut Duration,
    ) -> Result<()> {
        let channel = self
            .endpoint
            .connect()
            .await
            .map_err(|_| anyhow::anyhow!("Yellowstone connection failed"))?;
        let mut client = Grpc::new(channel);
        let (sender, receiver) = mpsc::channel(4);
        sender.try_send(Subscription {
            slots: HashMap::from([(
                "bushmaster".into(),
                SlotFilter {
                    filter_by_commitment: Some(true),
                },
            )]),
            commitment: Some(0),
            ping: None,
        })?;
        let mut request = Request::new(ReceiverStream::new(receiver));
        request.metadata_mut().insert("x-token", self.token.clone());
        let mut stream = timeout(Duration::from_secs(15), async {
            client
                .ready()
                .await
                .map_err(|_| anyhow::anyhow!("Yellowstone client unavailable"))?;
            let response = client
                .streaming(
                    request,
                    tonic::codegen::http::uri::PathAndQuery::from_static(
                        "/geyser.Geyser/Subscribe",
                    ),
                    ProstCodec::<Subscription, Update>::default(),
                )
                .await
                .map_err(|status| {
                    anyhow::anyhow!("Yellowstone subscription failed ({})", status.code())
                })?;
            Ok::<_, anyhow::Error>(response.into_inner())
        })
        .await
        .context("Yellowstone subscription timed out")??;
        info!("Yellowstone slot stream connected");
        let mut last_slot = Instant::now();
        loop {
            let update = timeout(Duration::from_secs(30), stream.message())
                .await
                .context("Yellowstone stream idle")?
                .map_err(|status| anyhow::anyhow!("Yellowstone stream error ({})", status.code()))?
                .context("Yellowstone closed the stream")?;
            if update.ping.is_some() {
                sender.try_send(Subscription {
                    slots: HashMap::new(),
                    commitment: None,
                    ping: Some(Ping { id: 1 }),
                })?;
            }
            if let Some(slot) = update.slot.filter(|slot| slot.status == 0) {
                last_slot = Instant::now();
                *delay = Duration::from_secs(1);
                slots.send(Some((slot.number, last_slot)))?;
            }
            ensure!(
                last_slot.elapsed() < Duration::from_secs(30),
                "Yellowstone stopped sending slots"
            );
        }
    }
}
