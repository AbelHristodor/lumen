# Program design

Issue 12.

## Why

A service is a list of points. An opening hymn. A poem with backing music. A pptx. A video. Today the operator shows the hymn from one tab and then changes tab and hunts for the next file while people wait. The Media tab has a list but it takes no hymns and no verses and it is gone when the app closes.

## Goal

The operator builds the whole service as one ordered list a day or two before. On the day every point is one click or one key away. Nobody changes tab or searches during the service.

## Words

* A program is a named ordered list of points. It is saved on this computer.
* A point is one entry of a program. It is a hymn or a Bible selection or an image or a video or a pptx file or a sound file.
* The open program is the one the Program tab shows.
* The live point is the last point of the open program that went live.

## Rules

1. A program holds every kind of thing the app can show.
2. There are several programs. Each has a name. The operator creates and renames and deletes them and switches between them.
3. There is always one program. Deleting the last one leaves a new empty one.
4. Every edit is saved at once. The app starts with the program that was open last.
5. A click on a point selects it and shows it in the preview. Go Live or Enter presents it. This is the same as the Hymns tab.
6. Nothing advances by itself. The operator starts every point.
7. The program stays editable while a point is live. An edit never changes what the projector shows or what the speakers play.
8. A point whose file or hymn or Bible version is gone stays in the list with a warning. The operator can point it at a new file.
9. Every action on the Program tab has a key.

## Tabs

The tabs become Program then Hymns then Bible then Themes then Settings.

* Program is new and is the first tab.
* Present is renamed to Hymns. Nothing else changes on it but the add button below.
* The Media tab is removed. The program takes over its list. The YouTube download moves to Settings.
* Cmd or Ctrl with 1 to 5 still switch tabs in the new order.
* The app starts on the Program tab when the open program has points. It starts on the Hymns tab when the program is empty.

## The Program tab

Two columns over the Live strip.

The left column is about 380 wide.

* A header with the name of the open program. A click opens the program menu. A second button opens the same menu.
* The add box.
* The list of points. One row per point with its number and a kind icon and a title and a small second line.
* A footer with the count of points. A toast shows there after a removal with an Undo action.

The second line of a row says the kind and one fact.

| Kind | Title | Second line |
|---|---|---|
| Hymn | number and title | Hymn and the slide count |
| Bible | the reference | Bible and the version and the slide count |
| Image | file name | Image |
| Video | file name | Video and the length |
| Pptx | file name | Slides and the page count |
| Sound | file name | Sound and the length |

Row states.

* Selected. The highlight the other lists use.
* Live. A gold outline and a LIVE tag.
* Done. Dimmed. A point is done when it went live in this run of the app and is no longer the live point. The marks are kept in memory only. They reset when the app starts and when the open program changes.
* Missing. A warning icon and the text File not found and a Locate button.

The right column is the preview of the selected point.

* A hymn and a Bible selection and a pptx show the slide with the slide thumbnails under it as on the Hymns tab.
* An image shows the image.
* A video shows the player with the transport the Media tab has today.
* A sound shows its name and length. Selecting a sound point never loads it and never touches music that is playing.
* Under the preview sit Go Live and Remove. A sound point also shows the screen switch described below.

The tab has no Theme card and no History card. Those stay on the Hymns tab.

An empty program shows a short hint and the add box and a place to drop files.

Drag a row to reorder as the Media list does today.

## Adding points

A new point goes after the selected point and becomes the selected point. With no selection it goes to the end. This one rule covers setup and a point added in the middle of a service.

### The add box

One text field at the top of the list. It searches three things at once and shows the results in a list under the field.

* Hymns. The same search the Hymns tab uses across every library.
* A Bible reference. The same parser the Bible bar uses with the main Bible version. A reference with no verse means the whole chapter.
* File names in the download folder.

A valid Bible reference comes first. Then hymns. Then files. Up and Down move through the results. The preview follows the highlighted result. Enter adds it. The field then clears and keeps the focus so the next point can be typed at once. Escape closes the results.

### Files

* Drop files anywhere on the Program tab.
* An Add files action opens the file dialog. Its key is Cmd or Ctrl with I.
* The accepted kinds are the ones the Media list takes today.

### From the other tabs

* The Hymns tab gets a plus on each row and an Add to program button next to Go Live.
* The Bible tab gets an Add to program button next to Go Live. It adds the selected verses.
* Cmd or Ctrl with Enter does the same on both tabs.
* Settings lists the finished downloads. Each row gets an Add to program button.
* Each add shows a short toast with the name of the program.

## Running the service

* Enter or Go Live presents the selected point. It becomes the live point.
* Left and Right and Space and B and the digits act on the live slides as today. Right on the last slide of a point does nothing. It never crosses into the next point.
* Next point puts the point after the live point live in one press. The selection moves with it so the preview and the thumbnails show the live point. Its key is Cmd or Ctrl with Right. Cmd or Ctrl with Left goes back one point.
* The Live strip gets a Next point button. The key and the button work on every tab.
* With no live point yet Next point takes the first point. On the last point it does nothing. It skips a missing point.
* A hymn or a verse presented straight from the Hymns tab or the Bible tab does not join the program. The live point stays where it was and Next point carries on from there.
* Removing the live point does not change the projector. Next point then takes the point that followed it.
* Removing a sound point that is playing does not stop the music. The player in the Live strip stays and its X stops it. The music slot no longer belongs to a row.
* The Live strip names the point and its place such as point 2 of 7 when the live content came from the program.

## Sound points

Going live on a sound point plays it in the one music slot the app has today. The player shows in the Live strip as today.

A sound point has a switch for what the projector shows while it plays.

* Black. The projector goes blank. This is the default.
* Keep screen. The projector keeps what it shows.
* Theme background. The projector shows the background of the active theme with no text.

The choice is saved with the point.

The music rules do not change. Music keeps playing when a slide point goes live. A video pauses it. One sound at a time.

## Missing things

* A file point is missing when its file is gone.
* A hymn point whose file is gone first looks for an indexed hymn with the same number and title the way history rows relink. It is missing only when that finds nothing.
* A Bible point is missing when its version is not installed.
* Locate opens the file dialog for a file point. The point then keeps its place and its settings and takes the new path.
* Locate on a hymn point or a Bible point opens the add box with the title typed in. The chosen result replaces the point.
* A missing point cannot go live.

## Programs

The program menu lists every program by name with its count of points. The open one is marked.

* A click or Enter switches to a program. Typing filters the list.
* New program creates an empty one named New program and starts the rename at once.
* Rename edits the name in place.
* Delete asks first. It names the program and its count of points.
* Two programs may share a name.

Switching the program does not change what the projector shows and does not stop the music. The live point is forgotten. The Live strip then shows the title of the live content with no point place.

Deleting the open program opens the next one in the list. Deleting the last one in the list opens the one before it.

## Keyboard

| Key | Action | Where |
|---|---|---|
| Cmd or Ctrl with 1 | open the Program tab | everywhere |
| Cmd or Ctrl with K or F | focus the add box | Program tab |
| Up and Down | move the selection | Program tab |
| Enter | go live on the selected point | Program tab |
| Cmd or Ctrl with Up or Down | move the selected point | Program tab |
| Delete or Backspace | remove the selected point | Program tab |
| Cmd or Ctrl with Z | bring back the last removed point | Program tab |
| Cmd or Ctrl with I | add files | Program tab |
| Cmd or Ctrl with P | open the program menu | Program tab |
| Cmd or Ctrl with N | new program | Program tab |
| F2 | rename the open program | Program tab |
| Cmd or Ctrl with Right or Left | next point or previous point | everywhere |
| Cmd or Ctrl with Enter | add to the program | Hymns and Bible tabs |
| the bracket keys | seek the video preview 10 seconds | Program tab |

Every row goes into `shortcuts::TABLE` so the sheet and the key pills stay in step.

Undo keeps one removal. It is cleared when the open program changes.

## Storage

* A `programs` folder in the app data folder. One JSON file per program. The file name is a stable id and never the program name.
* A program file holds the name and the list of points.
* A hymn point holds the path and the number and the title and the library name.
* A Bible point holds the version and the book and the chapter and the verse numbers. Extra versions are not stored. They come from the config when the point goes live as on the Bible tab.
* A file point holds the path and the kind. A sound point also holds its screen choice.
* The config gets one new key with the id of the open program.
* Files are written through `store.rs` so a crash never leaves half a file.
* A program file that does not parse is skipped with a log line. It is never deleted.

Nothing is migrated. The Media list lived in memory only.

## Not in scope

* Copying a program.
* Moving a program to another computer.
* A theme per point.
* Automatic advance from one point to the next.
* A YouTube link typed into the add box.
* Listing files from folders other than the download folder in the add box.

## Calls made without the user

The user approved the list below in chat as a whole. Each one is still a call of the designer.

* The keys in the table. The user asked for full keyboard support and chose none of the keys.
* A new point goes after the selected point.
* Done points are dimmed.
* One level of Undo for a removed point.
* The Program tab has no Theme card and no History card.
* The start tab depends on whether the open program is empty.
* Next point skips a missing point.
* Right never crosses into the next point. Today Right walks from one file of the Media list to the next.
* Selecting a sound point does not load it. Today selecting a sound row loads it paused.
* Black is the default screen for a sound point.
* Locate on a hymn or Bible point goes through the add box.
* Programs are listed by name and may share a name.
* Music keeps playing when its point is removed or the program changes. Today removing the sound row unloads it.
* After a program switch the Live strip drops the point place.
* Deleting the open program opens the next one in the list.

## Risks

* People who learned the Media tab in 2.4.4 lose it. The changelog must say where each thing went.
* A run of photos needs Next point for each photo. That is one key per photo as before but a different key.
* The add box mixes three searches. The order of the results may feel wrong for short queries such as a bare number. A bare number should stay a hymn.
* The Live strip control block has a fixed width. One more button has to fit.

## Left to the builder

* How much of `sda_core::deck` and `state/videos.rs` is reused or replaced. The lazy file loads and the one at a time pptx renders must survive.
* The order of work. A sensible split is the program model with storage and file points first. Then hymn and Bible points with Next point. Then the add box and missing points and Undo.
* The exact score mix inside the add box.
* The look of the toast and the menu within the existing widgets and palette.
