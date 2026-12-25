//! Ce que deux apps se disent pour s'appeler. Le son et l'image passent ailleurs : ces
//! signaux portent de quoi les chiffrer, et prouvent qui est au bout.

use messagerie_proto::{ConversationId, DeviceId, MessageId};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Error, sealed::encode};

/// Répondre et refuser pèsent le même poids.
const STEP: usize = 8 * 1024;
/// Le serveur sait de toute façon que c'est « écrit… » : inutile de le cacher.
const SMALL_STEP: usize = 128;
const LARGEST: usize = 3 * STEP;
const LARGEST_SDP: usize = 20 * 1024;
/// Au-delà, l'app de l'autre raconte n'importe quoi.
const LONGEST_SECONDS: u32 = 24 * 3_600;

/// `sdp` décrit une liaison WebRTC : ses adresses, et l'empreinte de sa clé.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallSignal {
    Ring {
        video: bool,
        sdp: String,
        /// L'heure de l'appel, en secondes depuis 1970 : le serveur ne peut pas faire
        /// sonner un vieil appel.
        at: i64,
    },
    Accept {
        sdp: String,
    },
    /// De l'appelant : c'est cet appareil qui a répondu le premier.
    Taken {
        device: DeviceId,
    },
    Decline,
    Busy,
    End,
    /// Pas un appel : cette personne est en train d'écrire.
    Typing,
    /// Le réseau a changé : la liaison est à refaire.
    Restart {
        sdp: String,
    },
    Restarted {
        sdp: String,
    },
    /// D'une app plus récente.
    #[serde(other)]
    Unknown,
}

/// Un signal reçu, dont on sait qui l'a envoyé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub conversation: ConversationId,
    pub call: MessageId,
    /// D'un autre de nos appareils.
    pub from_me: bool,
    pub device: DeviceId,
    pub signal: CallSignal,
}

/// Comment un appel s'est terminé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Missed,
    Declined,
    Answered { seconds: u32 },
}

impl Outcome {
    pub(crate) fn sensible(self) -> Self {
        match self {
            Self::Answered { seconds } => Self::Answered { seconds: seconds.min(LONGEST_SECONDS) },
            other => other,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Spoken {
    /// Le serveur ne peut pas attribuer un signal à un autre appareil.
    device: DeviceId,
    signal: CallSignal,
}

impl CallSignal {
    pub(crate) fn to_bytes(&self, device: DeviceId) -> Result<Zeroizing<Vec<u8>>, Error> {
        let mut bytes = encode(&Spoken { device, signal: self.clone() });
        let step = if *self == Self::Typing { SMALL_STEP } else { STEP };
        let length = bytes.len().next_multiple_of(step);
        if length > LARGEST || !self.is_sensible() {
            return Err(Error::InvalidMessage);
        }
        bytes.resize(length, 0);
        Ok(bytes)
    }

    /// `None` si ce n'est pas un signal de `device` que cette app comprend.
    pub(crate) fn from_bytes(bytes: &[u8], device: DeviceId) -> Option<Self> {
        let spoken: Spoken = ciborium::from_reader(bytes).ok()?;
        let signal = spoken.signal;
        (spoken.device == device && signal != Self::Unknown && signal.is_sensible())
            .then_some(signal)
    }

    fn is_sensible(&self) -> bool {
        match self {
            Self::Ring { sdp, .. }
            | Self::Accept { sdp }
            | Self::Restart { sdp }
            | Self::Restarted { sdp } => sdp.len() <= LARGEST_SDP,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(byte: u8) -> DeviceId {
        DeviceId::from_bytes([byte; 16])
    }

    #[test]
    fn every_signal_survives() {
        let sdp = "é\r\n".repeat(2_000);
        for signal in [
            CallSignal::Ring { video: true, sdp: sdp.clone(), at: 5 },
            CallSignal::Accept { sdp: sdp.clone() },
            CallSignal::Taken { device: device(7) },
            CallSignal::Decline,
            CallSignal::Busy,
            CallSignal::End,
            CallSignal::Typing,
            CallSignal::Restart { sdp: sdp.clone() },
            CallSignal::Restarted { sdp },
        ] {
            let bytes = signal.to_bytes(device(1)).unwrap();
            assert_eq!(CallSignal::from_bytes(&bytes, device(1)), Some(signal));
            assert_eq!(CallSignal::from_bytes(&bytes, device(2)), None);
        }
    }

    #[test]
    fn sizes_do_not_tell_an_answer_from_a_refusal() {
        let answer = CallSignal::Accept { sdp: "a".repeat(6_000) }.to_bytes(device(1)).unwrap();
        for other in [CallSignal::Decline, CallSignal::Busy, CallSignal::End] {
            assert_eq!(other.to_bytes(device(1)).unwrap().len(), answer.len());
        }
    }

    #[test]
    fn strange_signals_are_ignored() {
        #[derive(Serialize)]
        struct Strange {
            device: DeviceId,
            signal: serde_json::Value,
        }
        let write = |signal| encode(&Strange { device: device(1), signal });
        let hologram = write(serde_json::json!({ "kind": "hologram", "size": 3 }));
        let huge = write(serde_json::json!({ "kind": "accept", "sdp": "a".repeat(1 << 20) }));
        let ring = CallSignal::Ring { video: false, sdp: "a".repeat(100), at: 5 };
        let ring = ring.to_bytes(device(1)).unwrap();
        for bytes in [&hologram[..], &huge, &ring[..60], b""] {
            assert_eq!(CallSignal::from_bytes(bytes, device(1)), None);
        }
        assert!(CallSignal::Accept { sdp: "a".repeat(1 << 20) }.to_bytes(device(1)).is_err());
    }
}
