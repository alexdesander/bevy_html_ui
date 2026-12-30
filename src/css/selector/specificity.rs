//! How specific a selector is.

/// How specific a selector is: the number of its ids, then of its classes,
/// attributes and pseudo-classes, then of its types.
///
/// Each number takes 10 bits, and stays at the largest value if it does not
/// fit. This way comparing the numbers compares the specificities.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Specificity(pub u32);

impl Specificity {
    /// The largest value of each number.
    const MAX: u32 = (1 << 10) - 1;

    /// The specificity of so many ids, classes (with attributes and
    /// pseudo-classes) and types.
    pub const fn new(ids: u32, classes: u32, types: u32) -> Self {
        const fn saturate(count: u32) -> u32 {
            if count < Specificity::MAX {
                count
            } else {
                Specificity::MAX
            }
        }
        Self(saturate(ids) << 20 | saturate(classes) << 10 | saturate(types))
    }

    /// The number of ids.
    pub const fn ids(self) -> u32 {
        self.0 >> 20
    }

    /// The number of classes, attributes and pseudo-classes.
    pub const fn classes(self) -> u32 {
        self.0 >> 10 & Self::MAX
    }

    /// The number of types.
    pub const fn types(self) -> u32 {
        self.0 & Self::MAX
    }

    pub(super) fn add(self, other: Self) -> Self {
        Self::new(
            self.ids() + other.ids(),
            self.classes() + other.classes(),
            self.types() + other.types(),
        )
    }
}
