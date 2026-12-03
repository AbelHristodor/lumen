# Preview sound output

Status: design. Not built.

## Goal

The operator hears the sound of a Media video before it goes live. The
room hears nothing until the video is presented.

## Why

Today every sound goes to the system default output. The preview of the
Media tab plays through the same output as the live video. In a service
that output feeds the room mixer. So the operator cannot check a video
without the whole room hearing it.

## What exists

* `Sink::open` in `crates/sda-media/src/audio.rs` opens the system default
  output. There is no device choice anywhere.
* `Player::restart` in `crates/sda-media/src/player.rs` builds a new `Sink`
  for every segment. So a device opens on every seek.
* A `Sink` holds the device stream, the rodio player, the frame queue and
  the `SampleClock`. The queue and the clock are behind `Arc`.
* `VideosState.player` is the preview player. `present_from` in
  `state/videos.rs` hands that same `Arc` to `LiveState::go_deck`, so a
  previewed video goes live where it stands.
* `follow_live` sets `VideosState.player` to the live player when the
  selection follows the live slide. So the preview player and the live
  player are often one and the same.
* `workers::live_video` opens a live player for a video slide that has no
  player yet.
* `VideosState.music` is the music slot. Its player shows in the Live
  strip.
* One volume, `Config.video_volume`. `VideosMsg::Volume` sets it on the
  preview player and the music player.
* `one_sound` runs after every `App::update`. It pauses the music when the
  preview player or the live player plays.
* The display picker in `view/live_strip.rs` and `view/settings.rs` is a
  `pick_list` over a list that a task loads into `Msg::DisplaysListed`.
* rodio 0.23 brings cpal 0.18. cpal lists the output devices. Each has a
  `DeviceId` that turns into a string and back, and a readable name.
  `DeviceSinkBuilder::from_device` opens a chosen device.
  `with_error_callback` reports stream errors. No new dependency is needed.

## Decisions

Settled with the owner on 2026-12-03.

1. The preview sound of a video can go to a device that only the operator
   hears.
2. A picker in the Media tab sets the preview output.
3. A picker in Settings sets the room output. It defaults to the system
   default.
4. Present sends the sound to the room.
5. The room is fed by one normal PC output that goes to a mixer.

## Calls of the designer

The owner saw items 1 to 12 and said ok. They are not the owner's own
words. Item 13 was added while this file was written. The owner did not
see it.

1. Settings gets a Sound group with the room output picker. Its first
   entry is System default.
2. The config gains the room output and the preview output. No room output
   means the system default. No preview output means the same as the room.
3. The room output carries the live video and the music. A change in
   Settings moves both at once while they play.
4. A saved room output that is gone falls back to the system default.
   Settings shows a note.
5. A saved preview output that is gone makes the preview silent. It never
   falls back to the room.
6. When the preview output is the same device as the room output the Media
   tab shows a small warning. The room would hear the preview.
7. A preview on its own output does not pause the music.
8. The preview has its own volume once it has its own output. The room
   volume stays `video_volume`.
9. Each player opens its own device. A player can move to another output
   while it plays.
10. A player is on the room output exactly while it is the live player. At
    every other moment the preview player is on the preview output. So a
    video that was live and is stopped goes back to the preview output.
11. The volume slider of the Media transport sets the volume of the output
    its player is on now. It is the room volume while that player is live
    and the preview volume otherwise.
12. An output that disappears while it plays must not freeze the picture.
    The player applies the open rules again: the room falls back to the
    system default and the preview goes silent.
13. The Sound group is its own Settings section. The Display section is
    being changed by the multi display work, so a new section avoids a
    clash.

## Constraints

* The feature needs two output devices on the machine. One feeds the room
  and one feeds the operator. On many PCs the front jack and the rear jack
  are one device. Then a second device is needed: USB headphones, a USB
  sound adapter, Bluetooth headphones or a monitor with sound.
* With one device the app behaves as today. The preview output stays the
  same as the room.
* Plugging in headphones makes them the system default on many machines.
  With the room on System default the live sound then follows into the
  headphones. The warning of the Media tab shows in that case, and the
  hint of the room picker tells the operator to pick a device when he
  uses a preview output. Found while the plan was written. The owner did
  not see it.
* Tests never open a device. `LUMEN_NO_AUDIO` keeps its meaning.
* No new dependency. Do not turn on the `experimental` feature of rodio.
* The binary must still pass `link_test.rs`.

## Behavior

### The room output

* Settings has a Sound section. It holds one picker with the label of the
  room output.
* The entries are System default first, then every output device by name.
* A pick saves at once. The live player and the music player move to the
  new device at once. Their position and their play state hold.
* When the saved device is not connected, the room plays on the system
  default. The picker shows the saved name with a not connected mark. The
  saved choice stays, so it comes back when the device does.
* The device list loads at start and again each time a picker opens.

### The preview output

* The Media transport gets a picker beside the volume slider.
* The entries are Same as room first, then every output device by name.
* A pick saves at once. A preview player that is not live moves to the new
  device at once. Its position and its play state hold.
* When the saved device is not connected, the preview plays silent. The
  picture still runs. The picker shows the saved name with a not connected
  mark. The muted mark of the transport shows.
* When the picked device is the device the room plays on, a small warning
  shows beside the picker. This covers a pick of the device that is the
  system default while the room is on System default.

### Going live and back

* Present on a previewed video moves its player to the room output and to
  the room volume. The picture does not blink and the position holds.
* A live player that `workers::live_video` opens starts on the room output.
* When the live state lets go of a player that is still the preview
  player, it moves back to the preview output and the preview volume. Stop
  and a slide change both do this.
* While one video is live the operator can select another video row and
  play it. That preview is heard on the preview output only.

### Volume

* The room volume is `video_volume`. It applies to the live player and the
  music player. A change reaches every player that is on the room output,
  the live player too.
* The preview volume is a new saved value with a default of full. It
  applies to a preview player that is on its own output.
* With Same as room there is one volume as today.
* The music player in the Live strip always sets the room volume.

### One sound at a time

* The rule now covers only what the room hears.
* A preview on its own output never pauses the music, and play on the
  music never pauses that preview.
* A preview that plays on the room device still counts, as today. That is
  the case with Same as room and the case of the warning.
* The live player always counts.

### A device that disappears

* The sound of that player stops. The picture and the position run on.
* A room player moves to the system default. A preview player goes silent.
* No dialog shows. The pickers show the not connected mark the next time
  they are drawn with a fresh list.

## How

These are the parts the owner left to the designer. A builder may change
them if the behavior above stays the same.

### First step, a spike

Before the plan is final, run a throwaway program on this Mac that lists
the outputs through cpal and moves a playing tone from one device to
another. It answers three things:

* How the names and ids look. Linux ALSA is known to list many raw
  entries. Decide then whether the list needs a filter.
* How long the move takes and whether it clicks.
* What cpal reports when a device is pulled while it plays.

### sda-media

* A value names an output: the system default or one device id string.
  Each use also says what to do when the device is missing: fall back to
  the default or stay silent. The room uses the first and the preview the
  second.
* The missing device rule is decided when the device opens. Do not decide
  it from a cached list.
* A pure function takes the wanted output and the list of connected ids
  and returns the device to open or none. This is the part tests cover.
* A function lists the outputs as id, name and a flag for the system
  default.
* `Sink::open` takes the output. `Player::open` takes it too and keeps it,
  so every later segment opens the same one.
* `Player` gets a way to move to another output and a getter for the
  wanted output. The getter works with no device, so app tests can read
  it.
* The move keeps the running segment when it has a sink. It opens the new
  device, attaches a new source to the same queue and the same clock, and
  drops the old stream first so two sources never pull one queue. No
  ffmpeg child restarts and the frame source is not cleared.
* When the segment has no sink, as after a silent preview, the move
  restarts the segment at the current position the way a seek does. A
  short black frame is accepted in that rare case.
* A move to the output the player is already on does nothing.
* The stream error callback sets a flag. `tick` and the feeder path see it
  and apply the open rule again. `fall_back_to_wall_clock` already carries
  a player on when its sound is gone.

### sda-core

* `Config` gains three fields with serde defaults: the room output, the
  preview output and the preview volume. An output is saved as the id
  string plus the name, so a missing device can still be named.
* A saved output matches a connected device by its id alone. The name is
  only shown. A match by name could pick the wrong device and send the
  preview to the room. This is a call of the designer.
* The ids hold across a replug on the three systems. cpal 0.18.2 uses the
  device UID on macOS, the endpoint id on Windows and the pcm name on
  ALSA. If a device ever comes back under a new id, it counts as missing
  and the operator picks it again.
* An old config file loads with no room output, no preview output and a
  full preview volume.
* The struct literals of `Config` in `library.rs` and its tests need the
  new fields.
* `i18n::Strings` gains the new strings in En, It and Ro.

### sda-app

* The list of outputs lives on `App`. A task loads it and ends in one
  message, like `displays::list` and `Msg::DisplaysListed`. It runs at
  start. Each picker sends the reload through `on_open` of `pick_list`,
  which Iced 0.14.2 has.
* `workers::open_player` takes the output. `open_video` passes the preview
  output. `live_video` and `open_music` pass the room output.
* One function runs after every `App::update`, beside `one_sound`. It
  finds the output each open player should be on and moves any player that
  is elsewhere, then sets its volume. The preview player wants the room
  when it is the same `Arc` as the live player and the preview output
  otherwise. The live player and the music player want the room. This
  puts the routing in one place. No present, stop or slide change path
  needs its own line.
* `one_sound` and the music toggle skip a preview player whose output is
  not the room device.
* New messages: a room output pick in `SettingsMsg`, a preview output pick
  in `VideosMsg` and the outputs listed message. The volume message keeps
  its name and stays the room volume, because the slider of the Live
  strip sends it too. A new message sets the preview volume. The
  transport slider sends one or the other by rule 11.
* `view/settings.rs` gets the Sound section. `view/videos.rs` `transport`
  gets the picker and the warning.

### Docs

* `CLAUDE.md` gets the outputs, the routing function and the new config
  fields. `CHANGELOG.md` gets one line. `README.md` gets a short note on
  the two devices.

## Left to the builder

* The names of the new types, fields, messages and functions.
* Whether an output is an enum or a struct.
* The exact place and width of the picker in the transport, and the look
  of the warning and of the not connected mark.
* Whether the output list of Linux is filtered, after the spike.
* How the device flag reaches `tick`.

## Not in scope

* Faders, level meters and a mixer panel.
* One sound on both outputs at once. Two devices run on two clocks.
* A preview output for the music slot. A sound row is room sound.
* A separate volume for the music.
* Fade between outputs.
* A test tone button.
* Picking a channel pair of a multi channel device.

## What would make this a failure

* The room hears a preview while a preview output is picked and connected.
* The preview falls back to the room device when its own device is gone.
* The picture blinks or the position jumps when a previewed video goes
  live.
* A live video or the music goes silent because the saved room device is
  not connected.
* A pulled device freezes a playing video.
* A machine with one output behaves differently from today.

## Tests

Each test must fail when the behavior is missing. No test opens a device.

Media:

* The pure function: a room output whose device is missing gives the
  default. A preview output whose device is missing gives none. A
  connected device gives itself.
* A player keeps its wanted output across a seek.
* A move to another output keeps the position and the play state, with the
  fake ffmpeg.

Core:

* The three new fields survive a save and a load. An old file without them
  loads with the defaults.

App, with the `iced_test` simulator and the fake ffmpeg:

* With a preview output set, a preview player opens on it. A live player
  and a music player open on the room output.
* Present on a previewed video puts that player on the room output. Stop
  puts it back on the preview output.
* With a preview output set and the music playing, play on the preview
  keeps the music playing. With Same as room it pauses the music.
* With a preview on its own output playing, play on the music keeps the
  preview playing.
* The transport slider on a preview with its own output changes the
  preview volume and leaves `video_volume` and the music player alone.
* A room volume change reaches a live player that the worker opened.
* A room output pick in Settings is saved and reaches the live player and
  the music player.
* A preview output pick in the Media tab is saved and reaches the preview
  player. It does not reach a player that is live.
* The Media tab holds the warning when the preview output is the room
  device and holds none otherwise.
