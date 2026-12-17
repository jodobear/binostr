//! Benchmark protocol adapters. Events retain existing JSON/positional profiles.

use crate::{
    event::NostrEventJson,
    positional::{EventOwned, EventRef},
    stats::Format,
    NostrEvent,
};
use serde::{
    de::{self, SeqAccess, Visitor},
    ser::SerializeSeq,
    Deserialize, Deserializer, Serialize, Serializer,
};
use std::{collections::BTreeMap, fmt, io::Cursor};

pub const MAX_MESSAGE_BYTES: usize = 2 << 20;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authors: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<u16>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(flatten)]
    pub tags: BTreeMap<String, Vec<String>>,
}
impl Filter {
    pub fn matches(&self, event: &NostrEvent) -> bool {
        self.ids
            .as_ref()
            .is_none_or(|v| v.contains(&event.id_hex()))
            && self
                .authors
                .as_ref()
                .is_none_or(|v| v.contains(&event.pubkey_hex()))
            && self.kinds.as_ref().is_none_or(|v| v.contains(&event.kind))
            && self.since.is_none_or(|v| event.created_at >= v)
            && self.until.is_none_or(|v| event.created_at <= v)
            && self.tags.iter().all(|(key, values)| {
                key.strip_prefix('#').is_some_and(|name| {
                    event.tags.iter().any(|tag| {
                        tag.first().is_some_and(|key| key == name)
                            && tag.get(1).is_some_and(|value| values.contains(value))
                    })
                })
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Publish(NostrEvent),
    Event(String, NostrEvent),
    Req(String, Vec<Filter>),
    Ok(String, bool, String),
    Eose(String),
    Close(String),
}

struct EventWire<'a>(&'a NostrEvent);
impl Serialize for EventWire<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            NostrEventJson::from(self.0).serialize(serializer)
        } else {
            EventRef::from(self.0).serialize(serializer)
        }
    }
}
struct EventDecoded(NostrEvent);
impl<'de> Deserialize<'de> for EventDecoded {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let event = if deserializer.is_human_readable() {
            NostrEventJson::deserialize(deserializer)?
                .try_into()
                .map_err(de::Error::custom)?
        } else {
            EventOwned::deserialize(deserializer)?
                .try_into()
                .map_err(de::Error::custom)?
        };
        Ok(Self(event))
    }
}
impl Serialize for Message {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let len = match self {
            Self::Publish(_) | Self::Eose(_) | Self::Close(_) => 2,
            Self::Event(..) => 3,
            Self::Ok(..) => 4,
            Self::Req(_, filters) => filters.len() + 2,
        };
        let mut seq = serializer.serialize_seq(Some(len))?;
        match self {
            Self::Publish(event) => {
                seq.serialize_element("EVENT")?;
                seq.serialize_element(&EventWire(event))?;
            }
            Self::Event(id, event) => {
                seq.serialize_element("EVENT")?;
                seq.serialize_element(id)?;
                seq.serialize_element(&EventWire(event))?;
            }
            Self::Req(id, filters) => {
                seq.serialize_element("REQ")?;
                seq.serialize_element(id)?;
                for filter in filters {
                    seq.serialize_element(filter)?;
                }
            }
            Self::Ok(id, accepted, reason) => {
                seq.serialize_element("OK")?;
                seq.serialize_element(id)?;
                seq.serialize_element(accepted)?;
                seq.serialize_element(reason)?;
            }
            Self::Eose(id) => {
                seq.serialize_element("EOSE")?;
                seq.serialize_element(id)?;
            }
            Self::Close(id) => {
                seq.serialize_element("CLOSE")?;
                seq.serialize_element(id)?;
            }
        }
        seq.end()
    }
}
fn required<'de, T: Deserialize<'de>, A: SeqAccess<'de>>(seq: &mut A) -> Result<T, A::Error> {
    seq.next_element()?
        .ok_or_else(|| de::Error::custom("missing message field"))
}
impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MessageVisitor(bool);
        impl<'de> Visitor<'de> for MessageVisitor {
            type Value = Message;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("Nostr message array")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Message, A::Error> {
                let verb: String = required(&mut seq)?;
                let message = match verb.as_str() {
                    "EVENT" => {
                        // EVENT's second field is event object/array for publish, text for delivery.
                        #[derive(Deserialize)]
                        #[serde(untagged)]
                        enum First {
                            Id(String),
                            Json(NostrEventJson),
                            Packed(EventOwned),
                        }
                        match required::<First, _>(&mut seq)? {
                            First::Id(id) => {
                                Message::Event(id, required::<EventDecoded, _>(&mut seq)?.0)
                            }
                            First::Json(event) if self.0 => {
                                Message::Publish(event.try_into().map_err(de::Error::custom)?)
                            }
                            First::Packed(event) if !self.0 => {
                                Message::Publish(event.try_into().map_err(de::Error::custom)?)
                            }
                            _ => return Err(de::Error::custom("event profile mismatch")),
                        }
                    }
                    "REQ" => {
                        let id = required(&mut seq)?;
                        let mut filters = Vec::new();
                        while let Some(filter) = seq.next_element()? {
                            if filters.len() == 64 {
                                return Err(de::Error::custom("too many filters"));
                            }
                            filters.push(filter);
                        }
                        if filters.is_empty() {
                            return Err(de::Error::custom("REQ needs filter"));
                        }
                        return Ok(Message::Req(id, filters));
                    }
                    "OK" => Message::Ok(
                        required(&mut seq)?,
                        required(&mut seq)?,
                        required(&mut seq)?,
                    ),
                    "EOSE" => Message::Eose(required(&mut seq)?),
                    "CLOSE" => Message::Close(required(&mut seq)?),
                    _ => return Err(de::Error::custom("unsupported message")),
                };
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("extra message field"));
                }
                Ok(message)
            }
        }
        let human = deserializer.is_human_readable();
        deserializer.deserialize_seq(MessageVisitor(human))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProtocolError {
    #[error("unsupported transport codec")]
    UnsupportedCodec,
    #[error("message exceeds 2 MiB")]
    TooLarge,
    #[error("malformed message: {0}")]
    Malformed(String),
    #[error("trailing wire data")]
    TrailingData,
}
pub fn encode(message: &Message, format: Format) -> Result<Vec<u8>, ProtocolError> {
    let mut bytes = Vec::new();
    match format {
        Format::Json => {
            bytes =
                serde_json::to_vec(message).map_err(|e| ProtocolError::Malformed(e.to_string()))?
        }
        Format::CborPacked => ciborium::into_writer(message, &mut bytes)
            .map_err(|e| ProtocolError::Malformed(e.to_string()))?,
        Format::MessagePack => {
            bytes =
                rmp_serde::to_vec(message).map_err(|e| ProtocolError::Malformed(e.to_string()))?
        }
        _ => return Err(ProtocolError::UnsupportedCodec),
    }
    if bytes.len() >= MAX_MESSAGE_BYTES {
        return Err(ProtocolError::TooLarge);
    }
    Ok(bytes)
}
pub fn decode(bytes: &[u8], format: Format) -> Result<Message, ProtocolError> {
    if bytes.len() >= MAX_MESSAGE_BYTES {
        return Err(ProtocolError::TooLarge);
    }
    let mut cursor = Cursor::new(bytes);
    let message = match format {
        Format::Json => {
            return serde_json::from_slice(bytes)
                .map_err(|e| ProtocolError::Malformed(e.to_string()))
        }
        Format::CborPacked => ciborium::from_reader(&mut cursor)
            .map_err(|e| ProtocolError::Malformed(e.to_string()))?,
        Format::MessagePack => Message::deserialize(&mut rmp_serde::Deserializer::new(&mut cursor))
            .map_err(|e| ProtocolError::Malformed(e.to_string()))?,
        _ => return Err(ProtocolError::UnsupportedCodec),
    };
    if cursor.position() != bytes.len() as u64 {
        return Err(ProtocolError::TrailingData);
    }
    Ok(message)
}
