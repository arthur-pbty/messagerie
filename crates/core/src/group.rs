//! Discussion chiffrée entre les appareils de deux personnes, avec MLS.
//!
//! Un appareil y entre seul, avec l'état public déposé sur le serveur. Le
//! serveur n'est jamais cru sur parole : après chaque changement, chaque membre
//! doit être certifié par l'une des deux personnes.

use std::collections::{BTreeMap, HashSet};

use messagerie_proto::{AccountId, ConversationId, DeviceCertificate, DeviceId, Fixed, MessageId};
use openmls::prelude::{
    BasicCredential, Ciphersuite, Credential, CredentialWithKey, GroupId, LeafNodeIndex, Lifetime,
    MIXED_CIPHERTEXT_WIRE_FORMAT_POLICY, MlsGroup, MlsGroupJoinConfig, MlsMessageBodyIn,
    MlsMessageIn, MlsMessageOut, OpenMlsProvider, ProcessedMessageContent, SignatureScheme,
    tls_codec::{DeserializeBytes, Serialize as _},
};
use openmls_rust_crypto::OpenMlsRustCrypto;
use openmls_traits::signatures::{Signer, SignerError};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use zeroize::{Zeroize, Zeroizing};

use crate::{DeviceKeys, DeviceState, sealed::encode};

const SUITE: Ciphersuite = Ciphersuite::MLS_128_DHKEMX25519_CHACHA20POLY1305_SHA256_Ed25519;
const PADDING: usize = 128;

/// Quelqu'un dont les appareils ont leur place dans la discussion.
pub(crate) struct Person {
    pub(crate) account: AccountId,
    pub(crate) identity_key: [u8; 32],
}

/// À déposer sur le serveur après une entrée ou un changement de clés.
pub(crate) struct Change {
    /// Ce que les autres appareils doivent lire. Absent s'il n'y en a pas encore.
    pub(crate) mls: Option<Vec<u8>>,
    /// L'état public du groupe, avec lequel un nouvel appareil peut entrer.
    pub(crate) group_info: Vec<u8>,
    pub(crate) members: Vec<DeviceId>,
}

pub(crate) enum Read {
    Message {
        from: AccountId,
        id: MessageId,
        content: Zeroizing<Vec<u8>>,
    },
    /// Les clés ont changé.
    Changed,
}

/// Abîmé, déjà lu, chiffré avec d'autres clés, ou venu d'un intrus.
#[derive(Debug)]
pub(crate) struct Unusable;

/// Ce qu'un appareil garde d'une discussion : ses clés, qui changent sans cesse.
pub(crate) struct Group {
    provider: OpenMlsRustCrypto,
    mls: MlsGroup,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    id: ByteBuf,
    /// Trié, pour que le même état donne toujours les mêmes octets.
    values: BTreeMap<ByteBuf, ByteBuf>,
}

impl Group {
    /// Ouvre une discussion où il n'y a encore que cet appareil.
    pub(crate) fn start(conversation: &ConversationId, me: &DeviceState) -> (Self, Change) {
        Self::create(conversation, me, Lifetime::default())
    }

    fn create(
        conversation: &ConversationId,
        me: &DeviceState,
        lifetime: Lifetime,
    ) -> (Self, Change) {
        let provider = OpenMlsRustCrypto::default();
        let id = [&conversation.as_bytes()[..], &Fixed::<16>::random().0].concat();
        let mls = MlsGroup::builder()
            .with_group_id(GroupId::from_slice(&id))
            .ciphersuite(SUITE)
            .with_wire_format_policy(MIXED_CIPHERTEXT_WIRE_FORMAT_POLICY)
            .padding_size(PADDING)
            .max_past_epochs(0)
            .use_ratchet_tree_extension(true)
            .lifetime(lifetime)
            .build(&provider, &me.device, credential(me))
            .expect("rien ne vient de l'extérieur");
        let group = Self { provider, mls };
        let change = group.publish(me, None).expect("rien ne vient de l'extérieur");
        (group, change)
    }

    /// Entre dans une discussion, ou y revient après avoir perdu ses clés.
    pub(crate) fn join(
        conversation: &ConversationId,
        me: &DeviceState,
        people: &[Person],
        group_info: &[u8],
    ) -> Result<(Self, Change), Unusable> {
        let (group, commit) = Self::enter(me, group_info).ok_or(Unusable)?;
        if !group.mls.group_id().as_slice().starts_with(conversation.as_bytes())
            || !group.is_trusted(people)
        {
            return Err(Unusable);
        }
        let change = group.publish(me, Some(commit)).ok_or(Unusable)?;
        Ok((group, change))
    }

    /// Toujours à partir d'un stockage vide : OpenMLS 0.9.2 y laisserait sinon
    /// d'anciennes clés.
    fn enter(me: &DeviceState, group_info: &[u8]) -> Option<(Self, MlsMessageOut)> {
        let message = MlsMessageIn::tls_deserialize_exact_bytes(group_info).ok()?;
        let MlsMessageBodyIn::GroupInfo(group_info) = message.extract() else { return None };
        let config = MlsGroupJoinConfig::builder()
            .wire_format_policy(MIXED_CIPHERTEXT_WIRE_FORMAT_POLICY)
            .padding_size(PADDING)
            .max_past_epochs(0)
            .use_ratchet_tree_extension(true)
            .build();
        let provider = OpenMlsRustCrypto::default();
        let (mls, commit) = MlsGroup::external_commit_builder()
            .with_config(config)
            // Sinon, plus personne n'entrerait dans un groupe de plus de trois mois.
            .skip_lifetime_validation()
            .build_group(&provider, group_info, credential(me))
            .ok()?
            .load_psks(provider.storage())
            .ok()?
            .build(provider.rand(), provider.crypto(), &me.device, |_| true)
            .ok()?
            .finalize(&provider)
            .ok()?;
        Some((Self { provider, mls }, commit.into_commit()))
    }

    /// Exclut ces appareils et renouvelle les clés de celui-ci. `self` ne bouge
    /// pas : le serveur peut encore refuser ce changement.
    pub(crate) fn change(
        &self,
        me: &DeviceState,
        gone: &[DeviceId],
    ) -> Result<(Self, Change), Unusable> {
        let mut next = self.copy();
        let commit = next.commit(me, gone).ok_or(Unusable)?;
        let change = next.publish(me, Some(commit)).ok_or(Unusable)?;
        Ok((next, change))
    }

    fn commit(&mut self, me: &DeviceState, gone: &[DeviceId]) -> Option<MlsMessageOut> {
        let Self { provider, mls } = self;
        let places: Vec<_> = members(mls)?
            .into_iter()
            .filter(|(_, certificate)| gone.contains(&certificate.device_id))
            .map(|(place, _)| place)
            .collect();
        let commit = mls
            .commit_builder()
            .force_self_update(true)
            .propose_removals(places)
            .load_psks(provider.storage())
            .ok()?
            .build(provider.rand(), provider.crypto(), &me.device, |_| true)
            .ok()?
            .stage_commit(provider)
            .ok()?
            .into_commit();
        mls.merge_pending_commit(provider).ok()?;
        Some(commit)
    }

    fn publish(&self, me: &DeviceState, mls: Option<MlsMessageOut>) -> Option<Change> {
        let Self { provider, mls: group } = self;
        let group_info = group.export_group_info(provider.crypto(), &me.device, true).ok()?;
        let members = members(group)?.into_iter().map(|(_, certificate)| certificate.device_id);
        Some(Change {
            mls: match mls {
                Some(mls) => Some(mls.tls_serialize_detached().ok()?),
                None => None,
            },
            group_info: group_info.tls_serialize_detached().ok()?,
            members: members.collect(),
        })
    }

    /// À enregistrer avant d'envoyer : une clé ne doit jamais servir deux fois.
    pub(crate) fn encrypt(
        &mut self,
        me: &DeviceState,
        id: &MessageId,
        content: &[u8],
    ) -> Result<Vec<u8>, Unusable> {
        self.mls.set_aad(id.as_bytes().to_vec());
        let message = self.mls.create_message(&self.provider, &me.device, content);
        message.map_err(|_| Unusable)?.tls_serialize_detached().map_err(|_| Unusable)
    }

    /// En cas d'erreur, rien ne bouge.
    pub(crate) fn read(&mut self, people: &[Person], mls: &[u8]) -> Result<Read, Unusable> {
        let mut next = self.copy();
        let read = next.process(people, mls).ok_or(Unusable)?;
        *self = next;
        Ok(read)
    }

    fn process(&mut self, people: &[Person], mls: &[u8]) -> Option<Read> {
        let message = MlsMessageIn::tls_deserialize_exact_bytes(mls).ok()?;
        let message = message.try_into_protocol_message().ok()?;
        let processed = self.mls.process_message(&self.provider, message).ok()?;
        let from = certificate(processed.credential())?.account_id;
        let id = processed.aad().try_into().map(MessageId::from_bytes);
        match processed.into_content() {
            ProcessedMessageContent::ApplicationMessage(message) => {
                let content = Zeroizing::new(message.into_bytes());
                Some(Read::Message { from, id: id.ok()?, content })
            }
            ProcessedMessageContent::StagedCommitMessage(commit) => {
                self.mls.merge_staged_commit(&self.provider, *commit).ok()?;
                (self.mls.is_active() && self.is_trusted(people)).then_some(Read::Changed)
            }
            _ => None,
        }
    }

    /// Chaque membre est un appareil certifié par l'une de ces personnes, et
    /// aucun n'est là deux fois.
    fn is_trusted(&self, people: &[Person]) -> bool {
        let Some(members) = members(&self.mls) else { return false };
        let mut seen = HashSet::new();
        members.iter().all(|(_, certificate)| {
            seen.insert(certificate.device_id)
                && people.iter().any(|person| {
                    certificate.account_id == person.account
                        && certificate.verify(&person.identity_key)
                })
        })
    }

    fn copy(&self) -> Self {
        Self::load(self.save()).expect("cet état vient d'être chargé")
    }

    pub(crate) fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut saved = self.save();
        let bytes = encode(&saved);
        saved.values.values_mut().for_each(|value| value.zeroize());
        bytes
    }

    /// `None` si ces octets ne viennent pas de `to_bytes`.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Self::load(ciborium::from_reader(bytes).ok()?)
    }

    fn save(&self) -> Saved {
        let values = self.provider.storage().values.read().expect(ALONE);
        let copy = |bytes: &Vec<u8>| ByteBuf::from(bytes.clone());
        Saved {
            id: ByteBuf::from(self.mls.group_id().as_slice()),
            values: values.iter().map(|(key, value)| (copy(key), copy(value))).collect(),
        }
    }

    fn load(Saved { id, values }: Saved) -> Option<Self> {
        let provider = OpenMlsRustCrypto::default();
        let values = values.into_iter().map(|(key, value)| (key.into_vec(), value.into_vec()));
        *provider.storage().values.write().expect(ALONE) = values.collect();
        let mls = MlsGroup::load(provider.storage(), &GroupId::from_slice(&id)).ok()??;
        Some(Self { provider, mls })
    }
}

const ALONE: &str = "aucun autre fil n'utilise ce stockage";

impl Drop for Group {
    fn drop(&mut self) {
        let mut values = self.provider.storage().values.write().expect(ALONE);
        values.values_mut().for_each(Zeroize::zeroize);
    }
}

/// L'appareil se présente avec son certificat : c'est son identité dans MLS.
fn credential(me: &DeviceState) -> CredentialWithKey {
    CredentialWithKey {
        credential: BasicCredential::new(encode(&me.certificate).to_vec()).into(),
        signature_key: me.device.public_key().to_vec().into(),
    }
}

fn certificate(credential: &Credential) -> Option<DeviceCertificate> {
    let credential = BasicCredential::try_from(credential.clone()).ok()?;
    ciborium::from_reader(credential.identity()).ok()
}

/// La place et le certificat de chaque membre. `None` si l'un d'eux n'en a pas,
/// ou signe avec une autre clé que celle de son certificat.
fn members(mls: &MlsGroup) -> Option<Vec<(LeafNodeIndex, DeviceCertificate)>> {
    mls.members()
        .map(|member| {
            let certificate = certificate(&member.credential)?;
            let own_key = member.signature_key == certificate.device_key.0;
            own_key.then_some((member.index, certificate))
        })
        .collect()
}

impl Signer for DeviceKeys {
    fn sign(&self, payload: &[u8]) -> Result<Vec<u8>, SignerError> {
        Ok(self.sign_message(payload).to_vec())
    }

    fn signature_scheme(&self) -> SignatureScheme {
        SignatureScheme::ED25519
    }
}

#[cfg(test)]
mod tests {
    use rand::{RngCore, rngs::OsRng};

    use super::*;
    use crate::{DeviceKeys, Vault};

    struct Account {
        id: AccountId,
        vault: Vault,
    }

    impl Account {
        fn new(id: &str) -> Self {
            Self { id: id.parse().unwrap(), vault: Vault::generate() }
        }

        fn person(&self) -> Person {
            Person { account: self.id, identity_key: self.vault.identity_key() }
        }

        fn device(&self) -> DeviceState {
            let device = DeviceKeys::generate();
            DeviceState {
                account_id: self.id,
                name: String::new(),
                identity_key: self.vault.identity_key(),
                unconfirmed_code: None,
                recovery_in_doubt: false,
                certificate: self.vault.certify(&self.id, &device),
                device,
                account_keys: self.vault.account_keys().to_vec(),
                token: String::new(),
            }
        }
    }

    /// Une discussion entre Léa et Zoé, et ce que le serveur en garde.
    struct Room {
        id: ConversationId,
        people: [Person; 2],
        devices: Vec<(DeviceState, Group)>,
        group_info: Vec<u8>,
        members: Vec<DeviceId>,
    }

    impl Room {
        fn new(lea: &Account, zoe: &Account) -> Self {
            let id = ConversationId::between(&lea.id, &zoe.id);
            let me = lea.device();
            let (group, Change { mls, group_info, members }) = Group::start(&id, &me);
            assert!(mls.is_none() && members == [me.device.id]);
            let people = [lea.person(), zoe.person()];
            Self { id, people, devices: vec![(me, group)], group_info, members }
        }

        /// Deux appareils pour Léa, puis un pour Zoé.
        fn of_three() -> (Self, Account, Account) {
            let (lea, zoe) = (Account::new("K7Q4-9MTX"), Account::new("2345-6789"));
            let mut room = Self::new(&lea, &zoe);
            room.enter(lea.device());
            room.enter(zoe.device());
            (room, lea, zoe)
        }

        fn enter(&mut self, me: DeviceState) {
            let (group, change) =
                Group::join(&self.id, &me, &self.people, &self.group_info).ok().unwrap();
            self.follow(change, None);
            self.devices.push((me, group));
        }

        fn change(&mut self, author: usize, gone: &[DeviceId]) {
            let (me, group) = &self.devices[author];
            let (group, change) = group.change(me, gone).ok().unwrap();
            self.devices[author].1 = group;
            self.follow(change, Some(author));
        }

        /// Tous les autres lisent ce changement.
        fn follow(&mut self, change: Change, author: Option<usize>) {
            let mls = change.mls.unwrap();
            for (index, (_, group)) in self.devices.iter_mut().enumerate() {
                if Some(index) != author {
                    assert!(matches!(group.read(&self.people, &mls), Ok(Read::Changed)), "{index}");
                }
            }
            (self.group_info, self.members) = (change.group_info, change.members);
        }

        fn write(&mut self, author: usize, text: &str) -> Vec<u8> {
            let (me, group) = &mut self.devices[author];
            group.encrypt(me, &MessageId::random(), text.as_bytes()).ok().unwrap()
        }

        fn read(&mut self, reader: usize, mls: &[u8]) -> Option<(AccountId, String)> {
            match self.devices[reader].1.read(&self.people, mls) {
                Ok(Read::Message { from, content, .. }) => {
                    Some((from, String::from_utf8(content.to_vec()).unwrap()))
                }
                Ok(Read::Changed) => panic!("un message, pas un changement"),
                Err(Unusable) => None,
            }
        }

        /// Un message de chacun, lu par tous les autres.
        fn everyone_talks(&mut self) {
            for author in 0..self.devices.len() {
                let mls = self.write(author, "Ça va ?");
                let from = self.devices[author].0.account_id;
                for reader in (0..self.devices.len()).filter(|reader| *reader != author) {
                    assert_eq!(self.read(reader, &mls), Some((from, "Ça va ?".to_owned())));
                }
            }
        }
    }

    #[test]
    fn several_devices_can_talk() {
        let (mut room, ..) = Room::of_three();
        let devices: Vec<_> = room.devices.iter().map(|(me, _)| me.device.id).collect();
        assert_eq!(room.members, devices);
        room.everyone_talks();

        let id = MessageId::random();
        let (me, group) = &mut room.devices[0];
        let mls = group.encrypt(me, &id, b"oui").ok().unwrap();
        assert!(matches!(group.read(&room.people, &mls), Err(Unusable)), "écrit par lui-même");
        match room.devices[2].1.read(&room.people, &mls) {
            Ok(Read::Message { id: read, .. }) => assert_eq!(read, id),
            _ => panic!("illisible"),
        }
    }

    #[test]
    fn a_message_is_read_once() {
        let (mut room, ..) = Room::of_three();
        let mls = room.write(0, "oui");
        assert!(room.read(2, &mls).is_some());
        assert!(room.read(2, &mls).is_none());
        room.everyone_talks();
    }

    #[test]
    fn a_refused_change_is_forgotten() {
        let (mut room, ..) = Room::of_three();
        let (me, group) = &room.devices[0];
        // Le serveur a pris celui de Zoé avant.
        drop(group.change(me, &[]).ok().unwrap());
        room.change(2, &[]);
        room.everyone_talks();
        room.change(0, &[]);
        room.everyone_talks();
    }

    #[test]
    fn a_removed_device_reads_nothing_more() {
        let (mut room, ..) = Room::of_three();
        let (stolen, mut stolen_group) = room.devices.remove(1);
        let (me, group) = &room.devices[0];
        let (group, change) = group.change(me, &[stolen.device.id]).ok().unwrap();
        room.devices[0].1 = group;
        assert!(stolen_group.read(&room.people, change.mls.as_ref().unwrap()).is_err());
        room.follow(change, Some(0));

        let left: Vec<_> = room.devices.iter().map(|(me, _)| me.device.id).collect();
        assert_eq!(room.members, left);
        let mls = room.write(0, "sans toi");
        assert!(stolen_group.read(&room.people, &mls).is_err());
        room.everyone_talks();
    }

    #[test]
    fn a_device_that_lost_its_keys_comes_back() {
        let (mut room, ..) = Room::of_three();
        let (me, _) = room.devices.remove(1);
        room.enter(me);
        assert_eq!(room.members.len(), 3);
        room.everyone_talks();
    }

    #[test]
    fn an_intruder_is_refused() {
        let (mut room, lea, _) = Room::of_three();
        let stranger = Account::new("2345-678A").device();
        // Il se dit de Léa, mais elle n'a pas signé son certificat.
        let impostor = Account::new("K7Q4-9MTX").device();
        // Il a copié le certificat d'un appareil de Léa, mais n'a pas sa clé.
        let mut copycat = lea.device();
        copycat.certificate = lea.device().certificate.clone();

        for (who, intruder) in [stranger, impostor, copycat].into_iter().enumerate() {
            let (Group { provider, mls }, commit) =
                &Group::enter(&intruder, &room.group_info).unwrap();
            let commit = commit.tls_serialize_detached().unwrap();
            let group_info = mls.export_group_info(provider.crypto(), &intruder.device, true);
            let group_info = group_info.unwrap().tls_serialize_detached().unwrap();
            for (_, group) in &mut room.devices {
                let before = group.to_bytes();
                assert!(group.read(&room.people, &commit).is_err(), "intrus {who}");
                assert!(*group.to_bytes() == *before, "rien ne bouge");
            }
            assert!(Group::join(&room.id, &lea.device(), &room.people, &group_info).is_err());
            room.everyone_talks();
        }
    }

    #[test]
    fn a_group_from_another_conversation_is_refused() {
        let (room, lea, _) = Room::of_three();
        let other = ConversationId::between(&lea.id, &"2345-678A".parse().unwrap());
        assert!(Group::join(&other, &lea.device(), &room.people, &room.group_info).is_err());
        assert!(Group::join(&room.id, &lea.device(), &room.people, &room.group_info).is_ok());
    }

    // Sinon, plus aucun appareil ne pourrait entrer dans une vieille discussion.
    #[test]
    fn an_old_group_accepts_new_devices() {
        let (lea, zoe) = (Account::new("K7Q4-9MTX"), Account::new("2345-6789"));
        let mut room = Room::new(&lea, &zoe);
        let in_2020 = Lifetime::init(1_600_000_000, 1_600_100_000);
        let (group, change) = Group::create(&room.id, &room.devices[0].0, in_2020);
        room.devices[0].1 = group;
        room.group_info = change.group_info;
        room.enter(zoe.device());
        room.enter(lea.device());
        room.everyone_talks();
    }

    #[test]
    fn a_group_survives_a_restart() {
        let (mut room, _, zoe) = Room::of_three();
        for round in 0..3 {
            for (_, group) in &mut room.devices {
                let saved = group.to_bytes();
                *group = Group::from_bytes(&saved).unwrap();
                assert!(*group.to_bytes() == *saved, "le même état donne les mêmes octets");
            }
            room.everyone_talks();
            room.change(round % room.devices.len(), &[]);
            room.enter(zoe.device());
        }
        assert!(Group::from_bytes(b"abime").is_none());
        assert!(Group::from_bytes(&[]).is_none());
    }

    #[test]
    fn state_does_not_grow() {
        let (mut room, ..) = Room::of_three();
        let sizes = |room: &Room| -> Vec<usize> {
            room.devices.iter().map(|(_, group)| group.to_bytes().len()).collect()
        };
        // OpenMLS garde un secret pour chacun des 32 derniers changements.
        for round in 0..32 {
            room.change(round % 3, &[]);
        }
        let before = sizes(&room);
        for round in 0..20 {
            for _ in 0..10 {
                let mls = room.write(round % 3, "oui");
                for reader in (0..3).filter(|reader| *reader != round % 3) {
                    assert!(room.read(reader, &mls).is_some());
                }
            }
            room.change(round % 3, &[]);
        }
        for (before, after) in before.into_iter().zip(sizes(&room)) {
            assert!(after * 5 < before * 6, "{before} octets au départ, {after} ensuite");
        }
    }

    #[test]
    fn garbage_does_no_harm() {
        let (mut room, lea, _) = Room::of_three();
        let mls = room.write(0, "oui");
        let mut noise = vec![0; mls.len()];
        OsRng.fill_bytes(&mut noise);
        assert!(room.read(2, &noise).is_none() && room.read(2, &[]).is_none());
        for length in (0..mls.len()).step_by(7) {
            assert!(room.read(2, &mls[..length]).is_none(), "coupé à {length}");
        }
        for position in (0..mls.len()).step_by(7) {
            let mut damaged = mls.clone();
            damaged[position] ^= 1;
            assert!(room.read(2, &damaged).is_none(), "octet {position}");
        }
        assert!(room.read(2, &mls).is_some(), "le vrai message se lit encore");
        room.everyone_talks();

        for info in [&noise[..], &[], &room.group_info[..100]] {
            assert!(Group::join(&room.id, &lea.device(), &room.people, info).is_err());
        }
    }
}
