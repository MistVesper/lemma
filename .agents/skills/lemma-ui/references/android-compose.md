# Android components

Applies to `android-native/`, which uses Jetpack Compose with `androidx.compose.material3:material3` 1.5.0. Read [android-native/AGENTS.md](../../../../android-native/AGENTS.md) first.

## Theme

- Render every composable under `LemmaTheme`, in the app and in tests. Read colors, text styles, and shapes from `LemmaTheme`, and motion from `MaterialTheme.motionScheme`.
- Bridge the Lemma roles to Material through `MaterialExpressiveTheme`. Build its `ColorScheme` with the constructor: its 48 color parameters have no defaults, so an unmapped role fails to compile, while `lightColorScheme` and `darkColorScheme` fill omitted roles with baseline colors.
- Keep wallpaper colors out: never call `dynamicLightColorScheme` or `dynamicDarkColorScheme`.
- Provide `LocalContentColor` inside the theme and in every custom container that changes its background. `MaterialExpressiveTheme` does not provide it, its default is black, and ripples read it.
- Provide `LocalTextSelectionColors` with a `primary` handle and a background of 20% `primary`. The Material default of 40% reduces the contrast of selected text.

## Fills

- Place text fields, secondary buttons, and select triggers on `canvas` or `surface` with a `fill` background and no border; use `hover` while focused and `selected` while pressed.
- Never place a `fill` control on `surface-high`; the two roles are nearly equal in the dark theme. Dialogs and sheets therefore use `surface`.
- Keep the ripple on pressed controls. Adjacent fill steps differ too little to signal a press alone.
- Give each text field a persistent label, or a leading icon and a placeholder, and use `text-secondary` for the placeholder while the field has focus.
- On Android 14 and later, read `UiModeManager.getContrast()` and draw an outline in the `text` role around the focused control when the user raises contrast.

## Press shape

- Pass `shape` and `pressedShape` from `LemmaTheme.shapes` through `ButtonDefaults.shapes` or `IconButtonDefaults.shapes`. Both must be `CornerBasedShape`; other shapes switch without animation.
- Change the shape only on controls with a visible resting container.
- Keep every touch target at least 48dp.

## Motion

Provide `MotionScheme.expressive()` in the theme and select a spring by the property it drives:

| Change                                          | Spec                                      |
| ----------------------------------------------- | ----------------------------------------- |
| Color, opacity, border color                    | `fastEffectsSpec()`                       |
| Rotation, scale, or position of a small element | `fastSpatialSpec()`                       |
| Position of a page or large container           | `defaultSpatialSpec()`                    |
| Size that moves the content after it            | `defaultEffectsSpec()`                    |
| Progress driven by a gesture                    | `tween` with `LinearEasing`               |
| Repeating animation                             | `infiniteRepeatable` with `tween`         |

- Spatial springs overshoot their target, so never use them for color or opacity.
- Never hard-code `spring` parameters that a `MotionScheme` function provides.

## Automatic saves

- Build a settings page that saves itself on `AutoSavePage`. It floats `SaveStatusPill` below the top bar, commits on `ON_STOP`, and saves before it leaves.
- `AutoSavePage` clears focus on outside taps and on strict IME hide transitions (preserving closed-keyboard long-press paste), and `ImeAction.Done` clears focus.
- Wrap fields that are saved together in `commitOnFocusLeave`, and pass the same commit as `onDone` of each field.
- Save typed edits before a switch, check, or fetch that depends on them: tapping a control leaves the focus in the field.

## Numbers

- Enter numbers through `IntegerTextField` and `DecimalTextField`. They leave the text alone while it is typed, and clamp and commit it once the focus leaves, on Done, or when the field goes away.
- Call `clearFocus()` of the `FocusManager` before a button reads or changes the state such a field edits, because a tap leaves the focus in the field.

## Predictive back

- Pass `predictivePopEnterTransition` and `predictivePopExitTransition` to `NavHost`; its pop transitions do not apply during a gesture. Use a linear `tween`, because a spring reaches most of its distance in the first third of its duration and leaves no response for the rest of the gesture.
- Use the `ModalDrawerSheet` overload with a `drawerState` parameter. It handles the back gesture and covers the edge exposed when the drawer overshoots.
- Verify a completed gesture, a cancelled gesture, and a back button press separately.

## System animations

Skip highlights and item animations while `rememberAnimationsEnabled()` is false, which reads the animator duration scale of the system.

## Experimental APIs

- Prefer stable APIs. Put `@OptIn` on the smallest declaration that needs it, and never add a module-wide opt-in.
- Before upgrading `material3`, search `android-native/src` for `ExperimentalMaterial3` and compare each use with the release notes.

## Verification

- Test state, semantics, and final bounds instead of intermediate animation frames.
- Check ripples, text selection, focused fields, and dialogs in both themes on a device.
- Compiling the app requires consent under the root [AGENTS.md](../../../../AGENTS.md#verification).
