//! Code de secours : il ouvre le compte quand le mot de passe est oublié.

use std::fmt;

use messagerie_proto::code;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{Error, key::Key};

const PROOF: &str = "messagerie/v1/recovery/proof";

/// 24 caractères tirés au hasard, soit environ 118 bits : impossible à deviner.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(try_from = "String", into = "String")]
pub struct RecoveryCode([u8; 24]);

impl RecoveryCode {
    pub fn generate() -> Self {
        Self(code::random())
    }

    pub fn parse(text: &str) -> Result<Self, Error> {
        code::parse(text).map(Self).ok_or(Error::InvalidRecoveryCode)
    }

    /// Le code tel qu'il doit être montré et noté.
    pub fn reveal(&self) -> String {
        code::grouped(&self.0)
    }

    /// Preuve envoyée au serveur. Elle ne permet pas de retrouver le code, ni
    /// d'ouvrir le coffre.
    pub fn proof(&self) -> [u8; 32] {
        *Key::derive(&self.0, PROOF).as_bytes()
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl TryFrom<String> for RecoveryCode {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        Self::parse(&text)
    }
}

impl From<RecoveryCode> for String {
    fn from(code: RecoveryCode) -> String {
        code.reveal()
    }
}

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCode(…)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_survives_being_written_down_and_typed_back() {
        let code = RecoveryCode::generate();
        let written = code.reveal();
        assert_eq!(written.len(), 29, "6 groupes de 4 et 5 tirets");
        assert_eq!(RecoveryCode::parse(&written).unwrap(), code);
        assert_eq!(RecoveryCode::parse(&written.replace('-', " ").to_lowercase()).unwrap(), code);
    }

    #[test]
    fn incomplete_or_foreign_codes_are_refused() {
        for typed in
            ["", "K7Q4-9MTX", "2345-6789-ABCD-EFGH-JKMN-PQR", "2345-6789-ABCD-EFGH-JKMN-PQRO"]
        {
            assert_eq!(RecoveryCode::parse(typed), Err(Error::InvalidRecoveryCode), "{typed}");
        }
    }

    // Valeur calculée à part, avec le module hmac de Python. Si elle change, plus
    // aucun code de secours déjà noté ne fonctionne.
    #[test]
    fn proof_matches_an_independent_calculation() {
        let code = RecoveryCode::parse("2345-6789-ABCD-EFGH-JKMN-PQRS").unwrap();
        let hex: String = code.proof().iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hex, "f262acc00c056713b830d58c1c4dc807da86650b01b98acd2261b9ddac93d9d1");
    }
}
