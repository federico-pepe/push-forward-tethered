//! Live Mode or User Mode. The Push switches only when a program sends this message, and answers
//! with the same bytes on the Live and the User port. The User button alone does nothing.

/// Who gets the pads and may light them: the Live port or the User port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Live,
    User,
}

/// Ableton's number, model, command 0x0A. The commands next to it switch power and host mode: we
/// send no other one, ever.
const HEAD: [u8; 7] = [0xF0, 0x00, 0x21, 0x1D, 0x01, 0x01, 0x0A];

impl Mode {
    pub fn message(self) -> [u8; 9] {
        let mut all = [0; 9];
        all[..7].copy_from_slice(&HEAD);
        all[7] = u8::from(self == Mode::User);
        all[8] = 0xF7;
        all
    }

    pub fn read(bytes: &[u8]) -> Option<Mode> {
        match bytes.strip_prefix(&HEAD)? {
            [0, 0xF7] => Some(Mode::Live),
            [1, 0xF7] => Some(Mode::User),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_these_bytes() {
        let user = [0xF0, 0x00, 0x21, 0x1D, 0x01, 0x01, 0x0A, 0x01, 0xF7];
        let live = [0xF0, 0x00, 0x21, 0x1D, 0x01, 0x01, 0x0A, 0x00, 0xF7];
        assert_eq!(Mode::User.message(), user);
        assert_eq!(Mode::Live.message(), live);
        assert_eq!(Mode::read(&user), Some(Mode::User));
        assert_eq!(Mode::read(&live), Some(Mode::Live));
    }

    #[test]
    fn nothing_else_is_a_mode() {
        let user = Mode::User.message();
        let mut other_mode = user;
        other_mode[7] = 2;
        let mut other_command = user;
        other_command[6] = 0x39;
        let mut no_end = user;
        no_end[8] = 0;
        let long = [&user[..], &[0]].concat();
        for bytes in [
            &other_mode[..],
            &other_command,
            &no_end,
            &user[..8],
            &long,
            &[],
        ] {
            assert_eq!(Mode::read(bytes), None, "{bytes:?}");
        }
    }
}
