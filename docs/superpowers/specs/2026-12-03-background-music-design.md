# Background music

Status: built 2026-12-03. Plan in `docs/superpowers/plans/2026-12-03-background-music.md`.

## Goal

The operator plays a sound file as music while hymns, Bible verses or
photos are on the projector. A small music player sits in the Live strip
under the Prev and Next buttons. It is there on every tab. The operator
starts, pauses, seeks and stops the music at any moment. The music never
depends on what the projector shows.

## Why

A service has music before it starts, under a reading and between parts.
Today a sound can only play as a deck slide that turns the projector black,
or from the Media preview with no controls on the other tabs.

## What exists

This sits on the branch `feat/mp3-playback`. That work is commit `7cb3a77`.

* `sda_core::media::Kind::Audio` covers mp3, wav, m4a, flac, ogg, aac and
  opus.
* `Deck::push` gives a sound item one `SlideContent::Video` slide. Live then
  shows black and plays it. This design removes that.
* `sda_media::Player` has a sound only mode picked by extension. A thread
  feeds the sound, so it plays on while no window draws. This stays as is.
* `VideosState.player` is the preview player of the selected video or sound
  row. `select` in `state/videos.rs` drops it when another kind of row is
  selected. `present_from` hands it to `LiveState::go_deck`.
* `LiveState.player` is the player of the live video slide.
* `view/videos.rs` `transport` draws play, seek, step and volume for the
  preview player. It sends `VideosMsg::Toggle`, `Scrub`, `Seek`, `Step` and
  `Volume`.
* `view/live_strip.rs` draws one row: thumbnail, title, the four buttons,
  the display picker and the projector button.
* `App::subscription` adds `window::frames` as `Msg::Tick` only while live
  animates or the preview plays.
* `workers::audio_meta` probes the length of a sound row.

## Decisions

Settled with the owner on 2026-12-03.

1. The music plays under hymns and Bible verses. The operator decides when
   it starts and stops. Nothing else starts or stops it, except rule 3.
2. The player is in the Live strip under the Prev and Next buttons. It looks
   like a small audio player: play and pause, the file name, the time, a
   seek bar and a volume bar. It shows only while a sound is loaded.
3. A deck video and the music never play together. The one started last
   wins. A video that starts to play pauses the music. Play on the music
   pauses a playing video. This holds for a video with no sound track too,
   because that video is played as a whole.
4. The music does not come back by itself when the video ends. The operator
   presses play.

## Calls of the designer

The owner saw this list and said ok. They are not the owner's own words.

1. A sound is not a slide. It never takes the projector. A deck that goes
   live skips its sound rows.
2. The music player holds the last sound row the operator selected in the
   Media tab. Selecting a photo, a video or a pptx row keeps it.
3. Selecting another sound row swaps it in. The old sound stops.
4. Removing the row of the loaded sound or clearing the deck stops the music
   and hides the player.
5. Selecting a sound row loads it paused. Play starts it.
6. The song stops at its end. No loop and no next track. Play after the end
   starts it again from zero.
7. Go Live, Prev, Next, Blank, Stop, a tab change and the projector toggle
   never touch the music.
8. A moving video background of a theme is not a deck video. The music plays
   over it. The video preview of the Themes tab does not count either.
9. One volume for music and video. It is the `video_volume` of the config.
10. A small mark in the accent color shows that the music plays. It does not
    animate.
11. The time and the seek bar refresh about four times a second while the
    music plays. A playing song must not redraw the window every frame.
12. No new keyboard shortcut. Space keeps its job.
13. The Media preview card of a sound row shows the file name and no
    transport. The only music controls are in the Live strip.
14. Clear stays off while the deck is live, as it is today. This design does
    not change that guard. Clear works while a hymn or verses are live, and
    then it stops the music. The owner did not see this one. It was added
    after the review of this file.

## Behavior

### Sound rows

* A sound row keeps its icon, its name and its length.
* It has no slide number, because it has no slide.
* Present and Enter on a sound row do nothing. The Present button stays
  off when the deck holds only sounds.
* A deck with photos and sounds goes live with the photos only. Slide
  numbers count only real slides.
* A sound that fails to open shows the reason on its row, the way a failed
  video does. The player stays hidden.

### The music player

* It shows when a sound is loaded and its player is open. It shows on all
  five tabs.
* Left to right: the play or pause button, the playing mark, the file name,
  the position, the seek bar, the length, the volume bar.
* The file name is cut in the middle when it is long, as deck rows do.
* The seek bar shows the dragged value while it is dragged and seeks once
  on release. This is what the Media transport does today.
* The strip keeps its height. The thumbnail is 90 high, so two rows of
  controls fit beside it.
* The player has a fixed place in the controls column. The four buttons do
  not move when it shows or hides.

### One sound at a time

* The videos that count are the Media preview player and the live video
  player.
* Play on the music first pauses each of those that plays. A paused live
  video holds its picture on the projector.
* When a counted video plays while the music plays, the music is paused.
  This must hold for every way a video can start: the preview transport,
  Space, a video slide that goes live, a video that opens late, the end of
  a blank and play after the end.
* The pause keeps the position. Play goes on from there.

## Changed after the first build

Settled with the owner on 2026-12-03 after he saw the strip in the app.

* The empty room under the four buttons looked broken when no sound was
  loaded. The strip now follows the control deck layout the owner picked
  from three mockups: thumbnail, live info, a divider and a fixed
  control deck 420 wide on the right.
* The deck holds Prev and Next, then Blank and Stop, then the display picker
  and the Projector button. It looks the same in every state.
* The music player sits under the live title in the info column. It still
  shows only while a sound is loaded.
* The player has an X at its right end. It stops the sound and hides the
  player. The row stays in the deck. A click on the row loads the sound
  again. It does not ask first.
* The subtitle and the slide counter share one line.
* This replaces "The player is in the Live strip under the Prev and Next
  buttons" of decision 2 and the lines of "The music player" that place it
  in the controls column.

## How

These are the parts the owner left to the designer. A builder may change
them if the behavior above stays the same.

### sda-core

* `Deck::push` gives a sound item no slides. No other core change.

### sda-media

* No change. The sound only player and its feeder thread are used as built.

### sda-app state

* `VideosState` gets a music slot beside `player`. It holds the deck item
  id, the path, the open player and the scrub value of its seek bar.
* `select` on a sound row loads the music when that item is not the loaded
  one. It does not touch `VideosState.player` rules for videos. It no longer
  opens a preview player for a sound.
* The open runs on a worker like `workers::open_video` and ends in one
  message that names the item id. A result for an item that is no longer the
  loaded one is dropped.
* Removing the item and Clear drop the slot. Dropping the player stops the
  sound.
* `App::release_media` drops the slot too.
* The volume message sets the music player as well. A newly opened music
  player gets the current volume.

### Messages

* New `VideosMsg` variants for the music: toggle, scrub, seek and opened.
  Volume reuses `VideosMsg::Volume`.

### The rule

* One function checks the rule after every `App::update`: when the music
  plays and the preview player or the live player plays, pause the music.
* The music toggle pauses those two players before it plays the music, so
  the check then finds nothing to do.
* This puts the rule in one place. No play path of a video needs its own
  line.

### Refresh

* While the music plays the subscription adds a slow timer of about 250 ms.
  Its message calls `tick` on the music player, which marks the end of the
  song, and the view redraws with the new time.
* `window::frames` is not added for the music.

### View

* `live_strip.rs` wraps the four buttons and the music row in one column.
* The music row is built from the same widgets as `transport` in
  `view/videos.rs`. Share code only if it stays simple.
* The preview card of `view/videos.rs` shows the name for a sound row.

## Left to the builder

* The names of the new state, messages and functions.
* The glyphs. The icon font has Play and Square, which the Media transport
  uses for play and pause. A music glyph for the playing mark and for sound
  rows may be subset into the font the way `CLAUDE.md` says. Three small
  accent bars drawn with containers are fine too.
* The exact widths inside the music row.
* How the slow timer is made. Use what the Themes tab uses for its tick if
  that fits.
* Whether the music row and the Media transport share a function.

## Not in scope

* Loop, a playlist and auto advance to the next sound.
* Fade in, fade out and lowering the music under a video.
* A keyboard shortcut for the music.
* A separate volume for the music.
* Music that survives an app restart. The deck lives in memory only.
* A waveform or cover art.

## What would make this a failure

* The music stops or stutters when a hymn goes live, a slide changes, the
  tab changes or the window is hidden.
* A video and the music are heard together.
* The four live buttons move or the strip changes height when the player
  shows.
* A sound row turns the projector black.

## Tests

Each test must fail when the behavior is missing.

Core:

* A sound item has no slides and `Deck::slides` skips it.

App, with the `iced_test` simulator and the fake ffmpeg:

* Selecting a sound row loads the music paused. Selecting a photo row after
  it keeps the music.
* Selecting a second sound row swaps the music.
* Removing the music row drops the music. Clear drops it.
* A late open result for a sound that is no longer loaded is dropped.
* With the music playing: a hymn goes live, then Next, Blank and Stop. The
  music still plays after each.
* With the music playing, play on the preview video pauses the music.
* With the music playing, a live video slide whose player opens pauses the
  music.
* With a video playing, play on the music pauses the video and the music
  plays.
* The strip holds the music row on the Present tab when a sound is loaded
  and holds none when no sound is loaded.
* Presenting a deck of one photo and one sound gives one slide.
* A volume change reaches the music player.

The tests of the mp3 branch that expect a sound to be a slide or to open a
preview player change with this design.

By hand, by the owner:

* Play a real mp3, go live with a hymn, change slides and tabs, and listen.
* Minimize the app for a minute while it plays.
* Start a deck video while the music plays, then press play on the music.
* Look at the strip at the smallest window width.

## Docs

* `CLAUDE.md`: the Media tab paragraph and the Live strip.
* `CHANGELOG.md`: rewrite the Unreleased line of the mp3 branch. It says
  the projector shows black while a sound plays.
* `README.md`: the Media lines.
