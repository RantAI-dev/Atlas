//! How a VM is named on its server: its unit, its folder and its Linux account.
//!
//! `atlas-vm@.service` calls the account `vm-%i`, so that every VM has one of its own. Linux takes 31 characters
//! for that, and an id has 36. So these names are the same number written with the digits 0-9a-v: 26 of them.
//! `systemctl status` shows the usual form as well, after `-uuid`.

use uuid::Uuid;

const DIGITS: u32 = 26;
const RADIX: u32 = 32;

pub(crate) fn short_id(id: Uuid) -> String {
    let number = id.as_u128();
    let digit = |place| {
        let digit = (number >> (5 * place)) & 31;
        char::from_digit(u32::try_from(digit).unwrap_or(0), RADIX).unwrap_or('0')
    };
    (0..DIGITS).rev().map(digit).collect()
}

/// `None` for every other way to write the same number, so that one VM has one name.
pub(crate) fn from_short_id(text: &str) -> Option<Uuid> {
    let id = Uuid::from_u128(u128::from_str_radix(text, RADIX).ok()?);
    (short_id(id) == text).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_has_one_name_and_it_fits_an_account() {
        for (number, name) in [
            (0, "00000000000000000000000000"),
            (31, "0000000000000000000000000v"),
            (u128::MAX, "7vvvvvvvvvvvvvvvvvvvvvvvvv"),
        ] {
            let id = Uuid::from_u128(number);
            assert_eq!(short_id(id), name);
            assert_eq!(from_short_id(name), Some(id));
        }
        let id = Uuid::now_v7();
        assert_eq!(from_short_id(&short_id(id)), Some(id));
        assert!(format!("vm-{}", short_id(id)).len() <= 31);
    }

    #[test]
    fn another_way_to_write_a_name_is_no_vm() {
        for text in [
            "",
            "0",
            "+0000000000000000000000000",
            "0000000000000000000000000V",
            "80000000000000000000000000",
            "11111111-1111-1111-1111-111111111111",
        ] {
            assert_eq!(from_short_id(text), None, "{text}");
        }
    }
}
