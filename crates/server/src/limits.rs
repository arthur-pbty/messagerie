//! Nombre d'essais accordés, par adresse et par compte.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv6Addr},
    sync::{Mutex, PoisonError},
};

use messagerie_proto::{AccountId, api::ErrorCode};

use crate::error::ApiError;

const CLEANUP_SECONDS: i64 = 60;
const KNOWN_SECONDS: i64 = 7 * 24 * 3_600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Register,
    Login,
    Recover,
    /// Montrer un QR code pour connecter un appareil.
    Arrive,
    OpenInvitation,
    Invite,
    /// Un message ou un changement de clés.
    Write,
    /// Un signal d'appel.
    Call,
    /// « Écrit… ».
    Type,
}

/// `burst` essais d'un coup, puis un de plus toutes les `seconds` secondes.
struct Rate {
    burst: i64,
    seconds: i64,
}

impl Action {
    fn rate(self) -> Rate {
        match self {
            Self::Register | Self::Invite => Rate { burst: 20, seconds: 300 },
            Self::Login | Self::Recover | Self::Arrive => Rate { burst: 20, seconds: 60 },
            Self::OpenInvitation => Rate { burst: 60, seconds: 10 },
            Self::Write => Rate { burst: 100, seconds: 1 },
            Self::Call | Self::Type => Rate { burst: 60, seconds: 2 },
        }
    }
}

/// Essais visant un même compte, toutes adresses réunies.
const AGAINST_ACCOUNT: Rate = Rate { burst: 100, seconds: 36 };

#[derive(Default)]
pub struct Limits(Mutex<Attempts>);

#[derive(Default)]
struct Attempts {
    /// Le moment où chacun retrouvera tous ses essais.
    refilled_at: HashMap<(Action, Who), i64>,
    /// Les adresses d'où chaque compte s'est servi d'un appareil.
    known_until: HashMap<(IpAddr, AccountId), i64>,
    cleaned_at: i64,
}

#[derive(PartialEq, Eq, Hash)]
enum Who {
    Address(IpAddr),
    Account(AccountId),
}

impl Limits {
    /// Un appareil connecté à ce compte vient de se servir de cette adresse.
    pub fn recognize(&self, ip: IpAddr, account: AccountId, now: i64) {
        let mut attempts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        attempts.known_until.insert((subscriber(ip), account), now + KNOWN_SECONDS);
    }

    /// Compte l'essai d'un visiteur. L'adresse passe d'abord : une fois bloquée, elle ne peut
    /// plus user les essais du compte visé. Et là où ce compte a déjà un appareil,
    /// les essais des autres ne comptent pas : personne ne peut le mettre dehors.
    pub fn check(
        &self,
        action: Action,
        ip: IpAddr,
        account: Option<&AccountId>,
        now: i64,
    ) -> Result<(), ApiError> {
        let mut attempts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        attempts.clean(now);
        attempts.count((action, Who::Address(subscriber(ip))), &action.rate(), now)?;
        if let Some(account) = account.filter(|account| !attempts.knows(ip, account, now)) {
            attempts.count((action, Who::Account(*account)), &AGAINST_ACCOUNT, now)?;
        }
        Ok(())
    }

    /// Compte ce que fait un compte connecté, quelle que soit son adresse.
    pub fn check_account(
        &self,
        action: Action,
        account: &AccountId,
        now: i64,
    ) -> Result<(), ApiError> {
        let mut attempts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        attempts.clean(now);
        attempts.count((action, Who::Account(*account)), &action.rate(), now)
    }
}

impl Attempts {
    fn count(&mut self, who: (Action, Who), rate: &Rate, now: i64) -> Result<(), ApiError> {
        let refilled_at = self.refilled_at.entry(who).or_insert(now);
        let after = now.max(*refilled_at) + rate.seconds;
        if after - now > rate.burst * rate.seconds {
            return Err(ErrorCode::RateLimited.into());
        }
        *refilled_at = after;
        Ok(())
    }

    fn knows(&self, ip: IpAddr, account: &AccountId, now: i64) -> bool {
        self.known_until.get(&(subscriber(ip), *account)).is_some_and(|until| *until > now)
    }

    fn clean(&mut self, now: i64) {
        if now - self.cleaned_at >= CLEANUP_SECONDS {
            self.refilled_at.retain(|_, refilled_at| *refilled_at > now);
            self.known_until.retain(|_, until| *until > now);
            self.cleaned_at = now;
        }
    }
}

/// En IPv6, chaque abonné reçoit un bloc /64 entier.
fn subscriber(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).into(),
        ipv4 => ipv4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "203.0.113.1";

    fn victim() -> AccountId {
        "K7Q4-9MTX".parse().unwrap()
    }

    /// Nombre d'essais acceptés d'affilée, sans dépasser 1 000.
    fn accepted(
        limits: &Limits,
        action: Action,
        from: &str,
        account: Option<&AccountId>,
        now: i64,
    ) -> usize {
        let ip = from.parse().unwrap();
        (0..1_000).take_while(|_| limits.check(action, ip, account, now).is_ok()).count()
    }

    #[test]
    fn attempts_come_back_with_time() {
        for (action, seconds) in
            [(Action::Register, 300), (Action::Login, 60), (Action::Recover, 60)]
        {
            let limits = Limits::default();
            let at = |now| accepted(&limits, action, HOME, None, now);
            assert_eq!(at(0), 20, "{action:?}");
            assert_eq!(at(seconds - 1), 0, "{action:?}");
            assert_eq!(at(seconds), 1, "{action:?}");
            assert_eq!(at(3 * seconds), 2, "{action:?}");
            assert_eq!(at(1_000_000), 20, "{action:?}");
        }
    }

    #[test]
    fn actions_are_counted_separately() {
        let limits = Limits::default();
        assert_eq!(accepted(&limits, Action::Login, HOME, Some(&victim()), 0), 20);
        assert_eq!(accepted(&limits, Action::Recover, HOME, Some(&victim()), 0), 20);
    }

    #[test]
    fn an_account_is_protected_from_many_addresses() {
        let limits = Limits::default();
        let from_everywhere = |count: u32, now| {
            (0..count)
                .map(|n| IpAddr::from((0xCB00_7100 + n).to_be_bytes()))
                .filter(|ip| limits.check(Action::Login, *ip, Some(&victim()), now).is_ok())
                .count()
        };
        assert_eq!(from_everywhere(150, 0), 100);
        assert_eq!(from_everywhere(150, 3_600), 100);
        assert_eq!(from_everywhere(5, 3_636), 1);
    }

    #[test]
    fn a_blocked_address_does_not_use_up_the_account() {
        let limits = Limits::default();
        let attacker = "198.51.100.1".parse().unwrap();
        for _ in 0..1_000 {
            let _ = limits.check(Action::Login, attacker, Some(&victim()), 0);
        }
        assert_eq!(accepted(&limits, Action::Login, HOME, Some(&victim()), 0), 20);
    }

    #[test]
    fn a_known_address_does_not_depend_on_what_others_do() {
        let limits = Limits::default();
        let home: IpAddr = HOME.parse().unwrap();
        let other: AccountId = "2345-6789".parse().unwrap();
        limits.recognize(home, victim(), 0);
        let attack = |account: &AccountId, now| {
            for n in 0..200_u32 {
                let ip = IpAddr::from((0xC633_6400 + n).to_be_bytes());
                let _ = limits.check(Action::Login, ip, Some(account), now);
            }
        };
        attack(&victim(), 0);
        attack(&other, 0);
        assert_eq!(accepted(&limits, Action::Login, "192.0.2.1", Some(&victim()), 0), 0);
        assert_eq!(accepted(&limits, Action::Login, HOME, Some(&other), 0), 0, "pour ce compte-là");
        assert_eq!(accepted(&limits, Action::Login, HOME, Some(&victim()), 0), 19);

        let a_week_later = KNOWN_SECONDS + 1;
        attack(&victim(), a_week_later);
        assert_eq!(accepted(&limits, Action::Login, HOME, Some(&victim()), a_week_later), 0);
    }

    // Un abonné IPv6 dispose de milliards d'adresses, toutes dans le même bloc.
    #[test]
    fn an_ipv6_home_counts_as_one_address() {
        let limits = Limits::default();
        let from = |ip| accepted(&limits, Action::Login, ip, None, 0);
        assert_eq!(from("2001:db8:1:2::1"), 20);
        assert_eq!(from("2001:db8:1:2:ffff:ffff:ffff:ffff"), 0);
        assert_eq!(from("2001:db8:1:3::1"), 20);

        assert_eq!(from(HOME), 20);
        assert_eq!(from("::ffff:203.0.113.1"), 0, "la même adresse, écrite en IPv6");
    }

    #[test]
    fn old_visitors_are_forgotten() {
        let limits = Limits::default();
        for n in 0..500_u32 {
            limits.check(Action::Login, IpAddr::from(n.to_be_bytes()), None, 0).unwrap();
        }
        limits.check(Action::Login, HOME.parse().unwrap(), None, 1_000).unwrap();
        assert_eq!(limits.0.lock().unwrap().refilled_at.len(), 1);
    }
}
