//! The keywords of transitions and animations. Their other values are in
//! [`motion`](crate::css::motion).

use super::keywords::keywords;

keywords!(
    /// `transition-behavior`: whether discrete properties transition.
    TransitionBehavior { Normal = "normal", AllowDiscrete = "allow-discrete" }
);

keywords!(
    /// `animation-direction`.
    Direction {
        Normal = "normal",
        Reverse = "reverse",
        Alternate = "alternate",
        AlternateReverse = "alternate-reverse",
    }
);

keywords!(
    /// `animation-fill-mode`.
    FillMode { None = "none", Forwards = "forwards", Backwards = "backwards", Both = "both" }
);

keywords!(
    /// `animation-play-state`.
    PlayState { Running = "running", Paused = "paused" }
);
