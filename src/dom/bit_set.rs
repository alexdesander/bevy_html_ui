//! The macro behind the crate's sets of flags.

/// Defines a set of flags stored in an integer, with one constant per flag.
///
/// The integer is a `u8` unless its type is given in parentheses after the
/// name.
macro_rules! bit_set {
    ($(#[$meta:meta])* $vis:vis $name:ident { $($body:tt)* }) => {
        bit_set! { $(#[$meta])* $vis $name(u8) { $($body)* } }
    };
    ($(#[$meta:meta])* $vis:vis $name:ident($repr:ty) { $($(#[$flag_meta:meta])* $flag:ident = $bit:literal;)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
        $vis struct $name($repr);

        impl $name {
            $($(#[$flag_meta])* pub const $flag: Self = Self(1 << $bit);)*

            /// The set without any flag.
            pub const fn empty() -> Self {
                Self(0)
            }

            /// Whether no flag is set.
            pub const fn is_empty(self) -> bool {
                self.0 == 0
            }

            /// Whether every flag of `other` is set.
            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }

            /// Whether any flag of `other` is set.
            pub const fn intersects(self, other: Self) -> bool {
                self.0 & other.0 != 0
            }
        }

        impl ::std::ops::BitOr for $name {
            type Output = Self;

            fn bitor(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }
        }

        impl ::std::ops::BitOrAssign for $name {
            fn bitor_assign(&mut self, other: Self) {
                self.0 |= other.0;
            }
        }
    };
}

pub(crate) use bit_set;
