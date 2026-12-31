//! What a VM may be. The rules are D11 and D17 of docs/specs/run-a-vm.md, and its limits.

use platform::{ApiResult, Check};

use super::types::VmInput;
use crate::images::Image;

/// Accounts and groups that a Linux image has already, or that its packages make. An account with the name
/// of one of them cannot be made, and the VM would have nobody who can sign in.
const TAKEN: &str = "root daemon bin sys sync games man lp mail news uucp proxy www-data backup list irc nobody \
    nogroup adm tty disk kmem dialout fax voice cdrom floppy tape sudo audio dip operator src shadow utmp \
    video sasl plugdev staff users input kvm render sgx crontab netdev messagebus polkitd sshd tss \
    systemd-journal systemd-network systemd-resolve systemd-timesync admin wheel halt shutdown ftp lock \
    mem kernel chrony syslog uuidd tcpdump landscape pollinate lxd";

impl VmInput {
    /// Every field that is wrong. `image` is the one it names, when the project has it.
    pub(super) fn check(&self, image: Option<&Image>) -> ApiResult<()> {
        let mut check = Check::new();
        self.check_name(&mut check);
        check.range("cpus", self.cpus, 1..=256);
        let has_memory = (512..=16_777_216).contains(&self.memory_mib);
        // With units: a form asks for it in GiB.
        check.that("memoryMib", has_memory, "Use 512 MiB to 16 TiB.");
        check.range("diskGib", self.disk_gib, 1..=16_384);
        check.that("imageId", image.is_some(), "Choose an image from the list.");
        if let Some(image) = image {
            let needs = format!("{} needs {} GiB.", image.name, image.disk_gib);
            check.that("diskGib", self.disk_gib >= image.disk_gib, &needs);
        }
        self.check_account(&mut check);
        check.finish()
    }

    fn check_name(&self, check: &mut Check) {
        let name = &self.name;
        if !(1..=63).contains(&name.chars().count()) {
            check.that("name", false, "Use 1 to 63 characters.");
            return;
        }
        let fits = name_that_fits(name);
        let message = if fits.is_empty() {
            "Use only small letters, digits and hyphens, with no hyphen first or last.".to_owned()
        } else {
            format!("Use only small letters, digits and hyphens: {fits}")
        };
        check.that("name", *name == fits, &message);
    }

    fn check_account(&self, check: &mut Check) {
        let name = &self.user_name;
        let is_allowed = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-');
        let fits = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name.len() <= 32
            && name.chars().all(is_allowed);
        let rule = "Use 1 to 32 small letters, digits, _ and -, and begin with a letter.";
        check.that("userName", fits, rule);
        let is_free = !TAKEN.split_whitespace().any(|taken| taken == name);
        check.that("userName", is_free, "Linux already has this account.");

        let password = self.password.reveal();
        let length = password.chars().count();
        let few = format!("{length} characters. At least 8.");
        check.that("password", length >= 8, &few);
        check.that("password", length <= 128, "At most 128 characters.");
        let can_be_typed = !password.chars().any(char::is_control);
        check.that(
            "password",
            can_be_typed,
            "Use only characters that can be typed.",
        );
    }
}

/// The name itself when it is a good one, or the nearest that is.
fn name_that_fits(name: &str) -> String {
    let small = name.to_lowercase();
    let with_hyphens = small.replace(|c: char| !matches!(c, 'a'..='z' | '0'..='9' | '-'), "-");
    with_hyphens.trim_matches('-').to_owned()
}
