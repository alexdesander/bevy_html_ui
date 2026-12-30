use super::*;

#[test]
fn specs_repeat_the_shorter_lists_and_skip_a_none_property() {
    let properties = [
        TransitionProperty::All,
        TransitionProperty::Longhand(PropertyId::Opacity),
        TransitionProperty::Other("bogus".into()),
    ];
    let specs = transitions(
        &properties,
        &[1.0, 2.0],
        &[Easing::Linear],
        &[0.5],
        &[
            TransitionBehavior::AllowDiscrete,
            TransitionBehavior::Normal,
        ],
    );
    let durations: Vec<f32> = specs.iter().map(|spec| spec.duration).collect();
    assert_eq!(durations, [1.0, 2.0, 1.0]);
    assert_eq!(specs[2].behavior, TransitionBehavior::AllowDiscrete);
    assert_eq!(specs[1].easing, Easing::Linear);
    let none = transitions(&[TransitionProperty::None], &[1.0], &[], &[], &[]);
    assert!(none.is_empty());
    let animations = animations(AnimationListsRef {
        names: &[Some("a".into()), None, Some("c".into())],
        durations: &[1.0, 2.0],
        easings: &[Easing::Ease],
        delays: &[0.0],
        iterations: &[Iterations::Infinite],
        directions: &[Direction::Reverse],
        fills: &[FillMode::Both, FillMode::None],
        play_states: &[PlayState::Paused],
    });
    assert_eq!(animations.len(), 3);
    assert_eq!(animations[1].name, None);
    assert_eq!(animations[2].duration, 1.0);
    assert_eq!(animations[2].fill, FillMode::Both);
    assert_eq!(animations[2].iterations, Iterations::Infinite);
}
