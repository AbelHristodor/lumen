# Multi display projection design

## Why

Some rooms have more than one projection screen. Today Lumen opens one projector window on one display. The operator has to mirror the screens in the OS. Mirrored screens share one resolution and the setup is lost when a cable moves.

## Goal

The operator projects the live slide to several screens at once. A set of screens is saved as a preset and picked in the Live strip.

## Rules

1. Every screen shows the same slide. Each window draws it at the size of its own display.
2. With one extra monitor nothing changes. The app picks that monitor as today. No preset is needed and no preset UI shows.
3. A preset is a name plus a list of screens. Presets live in the config file.
4. The Live strip keeps one pick list next to the Projector button. It lists every connected display first. Then it lists every preset that has at least one connected screen.
5. A pick of a display projects to that display alone. A pick of a preset projects to every connected screen of that preset.
6. A change of the pick while the projector is on closes and opens only the windows that differ. A screen that stays never flickers.
7. The Projector button and Stop close every window.
8. When the active preset has no connected screen the app falls back to the single display choice. The saved preset stays active in the config so it comes back when its screens do.
9. When one window is closed by the OS the others stay open.

## Screen identity

A display index changes after a replug. A preset must not depend on it.

A saved screen holds the display name and its rectangle in logical points. A saved screen matches a connected display in two passes.

1. Same name and same rectangle.
2. Same name and same width and height. The first free display in OS order wins.

One display is never given to two saved screens. A saved screen with no match is missing.

The name is the friendly name from `display-info`. When that is empty the plain name is used. A trailing number in parentheses that macOS adds to equal monitors is dropped from the name.

## Settings

The Display section keeps the map and Identify and the default display pick list.

A Presets group sits under them. It shows when three or more displays are connected or when a preset exists.

Each preset is one row.

* A text field with the name.
* One small button per connected display with its number. The numbers match the map and Identify. A lit button means the display is in the preset. A click toggles it.
* A remove button.
* A hint under the row when a saved screen is missing.

A New preset button ends the group. A new preset starts with the name New preset and no screens.

An edit of the active preset while the projector is on moves the windows at once.

## Config

Three keys.

* `output_display` stays. It is the single display choice.
* `output_presets` is the list of presets. It is new and defaults to empty.
* `output_preset` is the index of the active preset. It is new and defaults to none.

An old config loads with no change. A pick of a single display clears `output_preset`. A removed preset fixes the index.

## Not in scope

* Different content per screen such as a stage view or a stream overlay.
* A hotplug watch. The display list refreshes when the Display section opens and on a toggle with fewer than two displays as today.
* A way to drop one missing screen from a preset. The user removes the preset.
* Unique preset names. Two presets may share a name.

## Calls made without the user

* The pick list lists displays and presets together. The user proposed presets only. This keeps the one monitor case the same as today with no migration.
* The fallback in rule 8.
* The Presets group hides under three displays.
* The preset label in the pick list is the name then found and total such as `Both walls · 2/2`.

## Risks

* Several fullscreen windows at once on macOS are not tried yet. It may depend on the setting Displays have separate Spaces.
* Each extra window is one more full screen draw per animated frame. A weak GPU with three screens and a shader background is not measured.
