//! How things move in the window. State changes run on springs, which carry on from where they
//! are when the state changes again halfway; things that appear fade in. gpui draws both at once
//! in their end state when `App::reduce_motion` is set, and draws no frames once they settle.

use std::time::Duration;

use ashpd::desktop::settings::{ReducedMotion, Settings};
use gpui::{
    Animation, AnimationElement, AnimationExt, AnimationPhase, App, ElementId, Hsla, IntoElement,
    Rgba, SpringAnimation, SpringConfig, Styled, ease_out_quint,
};

/// For controls: about a quarter of a second, without overshoot.
const CONTROL: SpringConfig = SpringConfig::new(500., 45., 1.);
/// For light and for larger parts of the window: about twice as long.
const LIGHT: SpringConfig = SpringConfig::new(120., 22., 1.);

pub fn control<T: gpui::SpringTarget>(target: T) -> SpringAnimation<T> {
    SpringAnimation::new(CONTROL).to(target)
}

pub fn light<T: gpui::SpringTarget>(target: T) -> SpringAnimation<T> {
    SpringAnimation::new(LIGHT).to(target)
}

/// The colour at `phase` between two. Mixes RGB, as going round the hue circle passes through
/// colours that are in neither.
pub fn mix(phase: AnimationPhase, from: Hsla, to: Hsla) -> Hsla {
    phase
        .interpolate_clamped(Rgba::from(from), Rgba::from(to))
        .into()
}

/// Fades `element` in when an element with this `id` first shows.
pub fn fade_in<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    element: E,
) -> AnimationElement<E> {
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(350)).with_easing(ease_out_quint()),
        Styled::opacity,
    )
}

/// Follow the desktop's reduced motion setting.
pub fn follow_desktop(cx: &App) {
    cx.spawn(async |cx| {
        let reduce = desktop_reduces_motion().await;
        cx.update(|cx| cx.set_reduce_motion(reduce));
    })
    .detach();
}

async fn desktop_reduces_motion() -> bool {
    let Ok(settings) = Settings::new().await else {
        return false;
    };
    if let Ok(motion) = settings.reduced_motion().await {
        return matches!(motion, ReducedMotion::ReducedMotion);
    }
    // Portals from before that setting; GNOME's passes on its own.
    settings
        .read::<bool>("org.gnome.desktop.interface", "enable-animations")
        .await
        .is_ok_and(|enabled| !enabled)
}
