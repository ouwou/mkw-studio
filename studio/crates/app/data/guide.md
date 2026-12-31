# Start here

## Welcome | help guide start
Everything about Mario Kart Wii and this studio, in plain words. Search at the left, or start with one of these:
- [[What "Stands in for" means]]: the setting that decides which special objects and sounds work in your track
- [[How a track is made]]: the pieces every track consists of
- [[Your first distribution]]: from a pile of tracks to a game you can play
- [[Why did my track break?]]: the usual problems and their fixes
- [[Words you'll meet]]: a short dictionary
Every course, object, road surface, item, vehicle and character has its own page. Object pages also tell how often other makers use an object, counted in @TRACKS@ different custom tracks, and which of the game's own courses have it.

## Setting up Dolphin and the game | first start install rom iso wbfs disc unpack european pal keyboard controller
The studio needs two things, once: **Dolphin**, the program that plays Wii games on a PC, and **your own copy of Mario Kart Wii**. The first page finds both if they are in the usual places. **Settings**, then **Set up again**, brings that page back.
- **Dolphin** is free. Use a current version: old ones can't unpack discs or start races directly.
- **The game** may be a disc image (.wbfs, .iso, .rvz and the like). The studio lets Dolphin unpack it once, which takes 2.6 GB. A folder that's already unpacked works too: it's the one with **files** and **sys** in it.
- **The American, European and Japanese versions** (RMCE01, RMCP01, RMCJ01) can do everything. The Korean one can't race or run distributions here, because its code is laid out differently; you can still make and change tracks with it.
### The first race
Without a save file the game goes to its menu instead of the race. So the first time, press A when it asks to make one. After that the race starts again by itself.
### Controls
Dolphin decides how you drive. A new Dolphin uses the keyboard: X is the A button, Z is B, the arrow keys steer. Its **Controllers** button changes that, or sets up a gamepad.

## What "Stands in for" means | slot property stands in for course replace special
Mario Kart Wii only knows its own 32 courses. A custom track has to pretend to be one of them. **Stands in for** is the course it pretends to be. Modders call this the track's **slot**.
It does not change how the track looks, its road, its laps or its shape. It changes these things:
- **Music**: unless the track has its own song, you hear the music of that course.
- **Special objects**: a few objects check which course is running, and do nothing, or only half their job, anywhere else.
- **Background sounds**: rivers, waterfalls, the sea and crowds are only heard in courses that have them.
- **A few effects**, such as freezing in cold water.
### Which one should I choose?
Leave it on **Automatic**. The studio looks at the objects in the track and picks a course where they work. A track with none of the special objects works in any slot; then it's Luigi Circuit.
Choose it yourself when the maker of the track names a slot, or when an object misbehaves.
### Objects that need a certain course
@BOUND@
### If you choose the wrong one
The race still works, but something is off: falling blocks you drive straight through, cones that don't do anything, a silent waterfall. Some objects can even stop the game. Change the setting, build again, done.
Two objects may need two different courses. Then one track can't have both, unless you pick which one matters more.

## Your first distribution | build pack play cups
A distribution is your own version of the game: your tracks in your cups, with your songs, rules, texts and graphics.
- Open **Distributions** and make a new one.
- Add tracks from the **Library**, or drop track files into the window.
- Put them into cups. Four or eight per cup look good in the game.
- Press **Play**. The studio builds everything and starts Dolphin.
In the game, the studio's own track browser appears where the cups used to be. It lists any number of cups, sorts by name and shows tags and pictures.
Your copy of the game is never changed. The build is a separate folder.
### Good to know
- [[What "Stands in for" means|Stands in for]] can stay on Automatic.
- **Music** takes mp3, ogg, flac, wav, m4a and the game's own format.
- **Laps** can be set for each track.

## Opening somebody's mod | import finished mod friend zip riivolution my stuff changes compare before after revert recolour
Drop a mod on the window, as a .zip or a folder, or use **Open a finished mod** on the **Changes** page. The studio copies everything into a distribution of your own. The mod you opened stays as it was.
- **Made with this studio**: cups, track names, tags, songs, texts and player colours all come back, ready to change.
- **Made for Riivolution**: every file that its list puts on the disc is taken. If it has several options, all of them are.
- **A folder of changed game files** works too. They're matched by name.
### Before and after
**Changes** lists everything that is different from the game: each character, vehicle, item, menu, picture, text, song, voice, video and rule. The same thing in many files is listed once.
- Click something to see it large. Pull the white line to go between before and after.
- **Change it**, or a double click, opens the right editor.
- **Back to the game's own** undoes only that one thing. Menu screens that share a look go back together; it says how many.
- Hold Ctrl to choose several, or press Ctrl A. You can then put them all back, or give many pictures another colour at once.
Ctrl Z takes back what you do on this page.

## The game, live | live menus browse screens real click edit running dolphin preview
**Live** runs the real Mario Kart Wii with your distribution inside the studio's window. What you see is what the game draws.
- Pick a screen on the left to go straight there, under **Menus**, or walk through them with the keys or an Xbox controller.
- The first screen takes about ten seconds: the game starts and your license is chosen. After that it's a few seconds each.
- The endings aren't in the list, because the game only shows them after a finished cup. Their films are under **Game files**, Videos.
- Turn on **Click parts to change them**, or hold Ctrl, and point at anything. A click opens that part in the menu editor.
- **Show my changes** starts the game again with what you changed, and goes back to the same screen.
The live game has its own save, copied from yours the first time. Nothing you do in it touches your real one.

## Racing in the studio | race test drive split screen multiplayer two players controller xbox triggers character vehicle live start corner restart
**Live** on a track, or F7, races on it inside the studio's window, with everything you changed, saved or not. Shift F7 starts where the camera is.
- Click a driver and a vehicle first. The pictures and names are those of the open distribution.
- On the left are the open track, the tracks of the distribution and your library. One click races on it.
- An Xbox controller works as soon as it's plugged in. **Triggers are gas and brake** changes the buttons to those of newer racing games.
- The **View** button, or **Race again**, starts the race over. F5 starts it with what you changed since.
- **Always start here** makes the race begin where you are now, without opponents, to try one corner over and over.
- **Show this place in the editor** jumps from the race to the same spot of the track. The race waits meanwhile.
- F11 shows only the game, on the whole screen. Esc goes back.
The picture is as sharp as a real Wii's. **Play** opens the race in Dolphin's own window instead, which can be sharper.

### Two to four players
**Players** in the race's options shares the screen, in races against the computer and in battles. Each player has a character and a vehicle.
- In Dolphin's own window and on a Wii, everyone after the first presses **A** once on a controller of their own before the race.
- In this window the first player can use the keyboard, if there is one controller less than players.
- The track browser of a distribution has the same choice: press **X** there for the race options.

## Giving it to a friend | share package zip netplay online together send version
**Pack for a friend** on the **Changes** page makes one .zip. Your friend unpacks it and opens **START.bat**. The first time, it asks where their game and Dolphin are.
- The game itself is not in it. Everyone needs their own copy.
- The .zip does hold every file you changed, and those are partly the game's own. Mind who you send it to.
- The **version** in its READ ME is the same only for exactly the same files. To play together online, everyone needs the same version, the same game file and the same Dolphin.
- A friend with the studio can drop the .zip on its window and go on from there.
- A distribution belongs to one region: the one of the game it was built with.
### On a real Wii
**Put on a Wii's memory card** on the **Changes** page writes the distribution onto an SD card the way Riivolution reads it: its list in the folder **riivolution**, its files in a folder of the mod's own. After a change, do it again: only what changed is copied.
- The Wii needs the Homebrew Channel, Riivolution and the game's own disc of the same region.
- The card must be FAT32. Anything else on it stays as it is.
- In Riivolution, switch the distribution on and choose **Launch**.
- A real Wii has less memory than Dolphin can give. Very large tracks that work in Dolphin may not start there.

## Changing the cups of a Pulsar or LE-CODE mod | config.pul lecode lpar ctgp mkw-sp cup icon track slot
Many big mods are made with **Pulsar** or **LE-CODE**, which bring their own cups. Drop such a mod's folder on the window and the **Cups** page shows them as they are in the game.
- Add, rename, move and take away cups, give them a picture, and swap, move or add tracks with their names, slots and music.
- **Save** writes only what changed into the mod's own files. The first time, what was there is kept beside it, so everything can be put back.
- **Start** runs the mod in Dolphin to look at the result.
- Everything else of the mod stays as it is, so its other features keep working.
- Work on a copy if the mod updates itself: an update may write its own cups again.

## Why did my track break? | problem crash freeze bug fix help
The button at the top right of a track says how many things are wrong with it. Each one has a sentence about why it matters, **Show me**, and where the studio knows how, a button that repairs it. **Repair everything** does them all as one step, which you can take back.
### The game freezes while loading
- An object's model file is missing from the track. **Health check** in the editor lists this.
- The collision is missing or damaged.
### The game freezes in the race
- An enemy or moving object has no [[Routes|route]] although it needs one.
- An object has a setting the game can't handle. Its page in this guide names the known ones.
- There is no [[Respawn points|respawn point]], or a checkpoint asks for one that doesn't exist.
### Laps don't count
- There must be a finish line: a [[Checkpoints|checkpoint]] whose "Must be crossed" is 0.
- Key checkpoints are numbered 1, 2, 3 and so on in driving order. A number left out does no harm.
### Karts fall through the road
- The road has no collision there, or its triangles face down.
### Computer drivers get stuck
- Their path points are too far apart, or a point is behind a wall. See [[CPU path points]].
### An object is there but does nothing
- It may need a certain slot. See [[What "Stands in for" means]].
### You always come back at the wrong place
- The checkpoint you crossed last names the respawn point. Check its number.

## Words you'll meet | glossary dictionary terms
- **Slot**: the course a custom track pretends to be. See [[What "Stands in for" means]].
- **SZS**: the packed file a track, vehicle or menu is stored in. See [[File types]].
- **KMP**: the part of a track that says where everything is: objects, checkpoints, paths, cameras.
- **KCL**: the collision: the invisible ground and walls karts actually drive on.
- **BRRES**: 3D models, their pictures and their animations.
- **Checkpoint**: an invisible line across the road that tells the game how far you are.
- **CC**: how fast a race is. See [[Engine classes]].
- **Mini-turbo**: the short boost after a long enough drift.
- **Trick**: a move in the air, off a ramp, which boosts you on landing.
- **Ultra shortcut**: skipping most of a lap by crossing the checkpoints in a way the maker didn't expect.
- **Retro course**: one of the 16 courses that first appeared in an older Mario Kart.
- **CT**: custom track. **CTGP** and **CTDX** are large collections of them.
- **ISO, WBFS, RVZ**: a whole game disc in one file.
- **Riivolution**: a way to load changed files over the game without changing the disc. Dolphin can do it by itself.
- **Region**: E is America, P is Europe, J is Japan, K is Korea. This studio works with the first three.

# Making tracks

## How a track is made | parts pieces basics
A track is one packed file with these pieces inside:
- **The model** (course_model.brres): what you see. It has no effect on driving.
- **The sky** (vrcorn_model.brres): the big backdrop.
- **The collision** (course.kcl): what karts drive on. Each triangle has a [[Road|surface]].
- **The layout** (course.kmp): objects, start, checkpoints, paths, respawns, cameras.
- **The minimap** (map_model.brres).
- **Extra models** for objects, unless the game always has them loaded.
- **Light, fog and glow** (the posteffect folder). See [[Fog]], [[Glow (bloom)]] and [[Lights]].
Under **Files**, *Export* saves any of them. The layout and the collision can also be saved as text (.json), to change them in another program or with a script; *Replace* takes them back. The collision can also be saved as .obj for 3D programs.
### What a track needs at least
- A model and a collision that fit together
- A [[Start position|start position]]
- A closed ring of [[Checkpoints|checkpoints]] with a finish line and key checkpoints
- At least one [[Respawn points|respawn point]]
- [[CPU path points]] all the way round. Your place in the race is worked out from checkpoints, but computer drivers need their path.
- [[Item path points]], so red shells and Bullet Bills follow the road

## Making a track from a 3D model | blender glb gltf obj import own model track
Build it in any 3D program and save it as **.glb** (or .gltf, .obj). Then choose **New track**, **From a 3D model**, or drop the file on the window. The studio paints it, makes the ground solid, finds the lap and places the start, checkpoints, CPU path, item boxes and cameras.

### Names that help
- A material or object with **road**, **grass**, **sand**, **ice**, **boost**, **wall**, **fall** or a similar word in its name gets that surface by itself. Everything can be changed before you bring it in.
- Something called **start** marks the starting line; its front shows the way to drive.
- Empty markers named like an object, such as **itembox** or **goomba**, become that object.

### Size
A road is comfortable when it is about 1,500 to 3,000 units wide and a kart is about 200 long. The window shows how long a lap will take, so you see right away whether the size suits.

### What works best
- Up to about 60,000 triangles for the whole track. The studio warns you before it gets too much.
- Pictures up to 1024 x 1024. Bigger ones are made smaller.
- One closed loop of road. If there are several ways, the shortest one that comes back to the start becomes the lap; you can change it under **Race**.

## Let an assistant do it (MCP) | claude ai agent mcp server cursor automatic test chat
Claude and other assistants that speak MCP can use everything the studio does. They can make a track from nothing, look at it, change it, build a distribution, and race it in a hidden Dolphin to see where karts fall or get stuck.
### Setting it up
Open **Settings**, **Assistants (MCP)**. **Copy for Claude Code** gives one line to paste into the terminal. **Copy for other programs** gives the piece that Claude Desktop, Cursor and others want in their settings file. Start the assistant again afterwards.
The game's folder has to be set, here or by the assistant. The window doesn't have to be open. If it is, what the assistant saves shows up by itself.
### What to ask for
- "Make a snowy track with a big jump and two shortcuts, then test it until nobody falls."
- "Put a lighthouse beside the start and make the water move faster."
- "Make a distribution of my ten newest tracks, with my own title picture."
- "Why do the computer drivers get stuck on this track?"

### What it can't do
It never changes the game's own files or other people's packs. Test races run without sound on a screen nobody sees, so they don't get in your way, though Dolphin does need part of the PC's power.
! An assistant can save files wherever it is told to. Let it work on copies of anything you can't replace.

## Changing the shape of a track | shape move edge soft block ramp vertices mesh edit reshape
Open a track and choose **Shape** (key 3). Click a piece to choose it, or drag a box around several. Then drag the arrows to move it, or type exact numbers at the side.
- **What a click takes**: the whole piece, everything with the same material, a single face, or only the solid ground under it.
- **Soft edge** pulls the surroundings along, less the further away. A flat field becomes a hill that way.
- **Take along** decides what moves too: the picture, the solid ground, and the race data that stands on it, such as item boxes and checkpoints.
- **Add** puts in ready blocks: floors, walls, ramps, boost pads, half-pipes, columns and more, already solid.
- **A 3D model** adds anything you made elsewhere.

Every step can be undone. When you're done, **Redraw the small map** makes the map in the corner match the road again.

### Taking a piece from another track
Open the track that has it, go to **Shape**, click the piece and press **Ctrl+C**. Open your own track, look at the place where it should stand, and press **Ctrl+V**. Its pictures, how it shines and moves, and the ground karts drive on come along.

## Building without a 3D program | build pull extrude bend twist arch copies repeat row grid ring scatter forest text sign picture house
The **Shape** page builds most things you'd otherwise need a 3D program for. Choose a piece, or single faces of it, and look under **Build on it**:
- **Pull out** raises faces with new walls around them. A house grows from a floor, a ledge from a wall. Below 0 it pushes in: pits, doorways.
- **Bend and roughen** changes the form of a whole piece: bent, twisted, wavy, rough.
- **Cut finer** makes smaller faces, so you can move single corners.
- **Many of it** makes copies in a line, a grid or a ring, along the road, or scattered around. Objects have the same on their own page.

Karts can drive on what you build, and undo takes back every step. Long jobs show how far they are and have a **Cancel** button.

## Gadgets | boost jump ramp spring conveyor belt cannon traffic cars trucks rails quiz gate sign ready made
**Shape > Gadgets** puts in whole things that are ready to drive: picture, solid ground, objects and routes together.
- **Cannon**: fly to the landing place first, look at the ground and press **Land where I look**. Then go to where it should stand and put it in. The road should run straight on behind the landing, because karts arrive fast.
- **Conveyor**: pushes karts along, back or sideways. You can feel it from a strength of about 20.
- **Traffic**: cars and trucks that follow the road, with or against the race.
- **Quiz gate**: a question and an answer for each lane. Only the right answer lets you through.
Everything lands in the open track as ordinary pieces and objects, so you can change it afterwards.

## Another look, mirrored, or the other way round | retexture theme reskin mirror reverse size scale light bake shadow clean strays
**Shape > The whole track** changes everything at once:
- **New look** keeps the road and swaps the pictures of road, land and walls, and the sky. **What is what** shows the studio's guess for every material, and you can change each by itself.
- **Light and shadows** works out sun, shadows and dark corners and paints them into the track.
- **Mirror, size, direction** makes a mirrored, larger or smaller version, or lets the race go the other way round. Cannons and boost ramps can't be turned round, so check those.
- **Clean up** takes out pieces far outside, and files the game never reads.

## Drawing roads and sculpting land | road street draw sculpt hill terrain brush smooth raise lower ground collision primitive
Under **Shape**, at the top:
- **Road**: click points on the track in driving order. *Build it* lays a road through them: seen, solid and with kerbs, walls, rails or pillars as you like. Each point has its own width and lean, and a road can end in a jump and go on at the next point.
- **Sculpt**: drag over the land to raise, lower, smooth, flatten, roughen or tint it. What karts touch goes along, and so does what stands on it. [ and ] change the size of the brush.
- **Solid ground** works on what karts touch alone: draw invisible walls and floors.

**Add something** has simple shapes from boxes to half pipes, spirals and arches.

The parts of the race don't draw themselves: after a new road, look at the start line, checkpoints and CPU routes under **Race**.

## Materials in full | material shader tev blend alpha depth stage light colour channel texture matrix store format
Click a surface under **Look**. Below its pictures:
- **Drawing**: which sides are seen, how see-through parts mix with what's behind, and holes.
- **Light and colours**: the colours the material brings along and how lights fall on it.
- **Where the pictures lie**: size, turn, place, and pictures that lie like a reflection.
- **How it's mixed**: ready-made mixes, or every step by hand.

**Copy the material** makes a second one to change, so other surfaces that share it stay as they are.

A picture's **format** decides how it looks and how much room it takes. *Compressed* is right for almost everything. *Soft edges* and *Full colour* need four to eight times as much.

**Play a GIF** turns a .gif into a moving picture on that surface.

## The small map | minimap map icon course map draw
**Look > Draw the small map** opens the map that's shown while racing. *Draw it for me* makes one from the road; after that it can be drawn on, moved and turned. The grey picture below it is the track from above.

The game places the dots of the drivers by the size and place of the map, so what you draw lies where it is on the track.

## The flight before a race | opening intro camera timeline keyframe shot
**Cameras** shows a timeline. Move its line to a moment, bring the 3D view to where the camera should be, and press **K**. The camera flies from one moment to the next. *Make one* builds a whole flight around the track to start from.

The game shows each camera for a while and then cuts to the next. A note tells you if one ends too early.
To see it in the real game, turn on *Flight over the track first* before a test. In your mods races start with it by itself, unless you turn that off under **Distributions**. A skips it.

## Older versions of a track | history versions compare difference undo restore
Every save keeps the version before it. **History** lists them. Pick one to see in the 3D view what came, went and moved since. *Go back to this version* brings it back, and that can be undone too.

A name for a version keeps it from being cleared away. Of the others, the newest 200 stay.

## Your own character or vehicle | custom character model skin rig kart bike import driver
Open **Game files**, pick any file of the character or vehicle, and press **Replace** under **Your own model**. The studio changes every copy the game has: all vehicles, split screen and the menus.

### The easy way
Any model that stands with its arms stretched out to the sides (a T) works. The studio hangs it on the original's skeleton by itself, so it sits, steers, leans and celebrates.

### The exact way
Press the arrow next to **Replace** to save the original as a .glb with its bones. In Blender, fit your model to those bones, and bring the file back. The names of the bones must stay.

### Movements and bones
**Game files**, pick a character or vehicle, then **Movements and bones** at the right.
- Click a movement to play it. The strip below stops it at any moment.
- **Save for Blender** writes the model with its bones and all movements into one .glb. **Take in** reads such a file back, or takes the movements of another game file.
- **Show the bones**, click one, and change its turn, place or size at that moment. This makes a point on the strip, and the bone goes smoothly through its points.
- **At rest** changes the skeleton itself. With *The body stays where it is*, only the point the bone turns around moves.

The game asks for movements by name: *wait* is the start line, *drive* is steering, from left to right. Keep the names and lengths, or a driver looks to the wrong side in bends.

For the models of your own track there's a button under **Look**: *Models, movements and bones*.

### Vehicles
A vehicle is made of parts that move by themselves: body, handlebars and wheels. Name your objects after them, as the saved original shows, and the wheels will turn. A model without such names becomes the body.

### Good to know
- Characters keep the size of the original, since the seats and the handlebars are made for it.
- About 3,000 triangles look good and stay fast with twelve racers.
- The voice and the small picture on the map are changed under **Sound** and in the menu pictures.

## How laps are counted | lap checkpoint key ultra shortcut
The road is cut into slices by checkpoints. The game always knows which slice you're in and which key checkpoint you crossed last.
A lap counts when you cross the finish line (key 0) **after the last key checkpoint**. Crossing them in the wrong order, or skipping one, means the lap doesn't count.
- Put key checkpoints about a quarter of a lap apart, and one shortly after the finish line.
- Put one behind every place where people could cut the track.
- Too few key checkpoints allow an ultra shortcut. Too many, close to a wide shortcut, make honest laps fail.

## Size and speed | units scale meters
Lengths are in the game's own units. Some measures help to get a feeling for them:
- Speed is in units per frame, 60 frames a second. A kart with top speed 80 covers 4,800 units each second in 150cc.
- A lap of 30 seconds at that speed is about 144,000 units long.
- For a feeling of size, put an item box or a Goomba on the road and look at it.

## Fog | bfg distance haze
Fog blends far things into one colour. A track has up to four kinds of it, stored in posteffect.bfg.
- **Where it starts and ends** are distances from the camera. Before the start there is none; behind the end you see only fog.
- **The colour** should match the bottom of the sky, or the edge of the world shows.
- **How it thickens** decides the curve in between: evenly, or slowly first and then fast.
A track normally uses the first fog everywhere. An [[Areas|area]] that does "Fog" switches to another one for a tunnel or a cave.
A track without fog can get one there too: open it in the editor under **Look** and see the result at once.

## Glow (bloom) | bblm bloom brightness
Glow makes bright places shine over their edges. It's stored in posteffect.bblm.
- **From which brightness** decides which places glow at all.
- **How strong** decides how much.
- **How wide** decides how far the shine spreads.
Too much of it makes a bright track milky. Many custom tracks turn it down or remove it.

## Lights | blight blmap shading
Karts, characters and objects are lit by the lights in posteffect.blight; the road usually has its light painted on already.
- **Surrounding light** reaches everything from everywhere.
- **Directional lights** act like the sun: only their direction matters.
- **Point lights and spotlights** stand somewhere and fade with distance.
Materials then look up their shine in a light map made from these lights (posteffect.blmap).

## Particles | effect breff breft dust smoke
Dust, sparks, splashes, smoke and boost flames are made of small flat pictures that appear, move, change and vanish. That's a particle effect.
- A **breff** file says how they behave: how many, how fast, how long they live, how size and colour change.
- A **breft** file holds the pictures.

### Changing them
- **Drift sparks, boosts, dust, shells and explosions** are shared by all races. Find them under **Game files**, **Particles**. Changes go into the open distribution.
- **Torches, lava, fireworks and other things of a track** are listed under **Look** in the editor.

### How one is made
A file holds several sources. Some show nothing and only start others, so an explosion can be flash, smoke and sparks at once.
- **Bright and dark parts** of the picture each get a colour. A white dot with yellow as bright and red as dark becomes a flame.
- **Adding light** suits fire and sparks: where many overlap it gets brighter. Smoke and dust are drawn over what's behind instead.
- **Over its life** a particle can change size, colour, turn and how visible it is. Most fade out at the end, or they would vanish all at once.
- **Pull** makes sparks fall and flames rise. **Speeds up or slows down** below 1 is what makes smoke drift to a halt.
**Recolour** turns every colour round the colour wheel in one step. 180 makes orange fire blue.

## Moving textures | animation water conveyor scroll slide flash sign screen colour
A material can slide, turn, grow, swap its picture or change colour over time. Water, boost panels, conveyor belts and glowing signs work this way.

Click a surface under **Look**. Each of its pictures has its own movement:
- **Make it move** starts an even movement. *Slides sideways* and *Slides up* are in pictures a second, *Turns* in rounds a second.
- **Shape it by hand** gives it curves, for things that sway, jerk or pulse. Drag the points; double-click for a new one.
- **Change its picture over time** shows one picture after another. *From this PC* adds a new one to the track.
- **Changing colours** blends between colours you choose. What the colour does depends on the material.

The 3D view plays all of it at the speed of the game.

**Loops.** A movement repeats after a while, and it only looks smooth if the picture has moved by a whole number of pictures by then. The studio picks a length that fits your speeds, so a number can shift by a hair.

**What shares a length.** Everything in one animation file has the same length. The track and its sky play every animation file they hold, so the studio makes a new one when a length doesn't fit. Objects ask for theirs by name, so an object can only move in the ways it already does, though you can change those.

**Costs.** Movement costs next to nothing. New pictures take up memory like any other.

## Things that happen at a set time | timed clock event object shortcut open close path fall route speed seconds frames settings

Many objects run by the race clock. Click one in the 3D view and its settings show up with names. Two units come up again and again:

- **Seconds**, for slow things such as belts that turn around.
- **Frames**, for exact things. 60 frames are 1 second, so 90 is a second and a half.

The count begins with the countdown, 4 seconds before "GO". Something set to 10 seconds happens when the race clock shows 6.

### Make things take turns

Give each object the same round but a different **head start** or **waits first**. Three walls with 0, 60 and 120 move one second apart.

### Let the road fall

The falling road pieces and the pillars each have their own time to fall. There is one for each engine class, because faster karts get there sooner. Ghost Valley blocks fall when someone drives on them. Only time trials and online races use their set time.

### Tell the computer drivers

Computer drivers can't see that a road is gone. Add the object **CPU path switch** for that:

- **Step 1**: the number of the CPU path, whether it is open or closed, how many seconds that lasts, and which step comes next.
- **Step 2**: the same without a path (-1). A time of 0 means it stays that way.
- To repeat forever, let the last step point back to an earlier one.

### Move along a route

An object with a route takes its first setting as its **speed**. Without a route that setting does nothing, unless the object uses it for something else.

# How racing works

## Engine classes | cc 50 100 150 mirror speed
- **50cc**: everyone drives at 80% of full speed.
- **100cc**: 90%.
- **150cc**: full speed.
- **Mirror**: 150cc with left and right swapped.
Time trials and most custom track packs use 150cc. Computer drivers also get better with each class.

## Drifting and mini-turbos | boost drift bike kart super
Hold drift through a curve and sparks appear: that's a mini-turbo charging. Let go to use it.
- With **manual** drift you choose when to drift, and get mini-turbos.
- With **automatic** drift the kart turns by itself, but never gets a mini-turbo.
- **Karts** can charge a second, orange stage that lasts longer.
- **Bikes** have no orange stage. They can do a **wheelie** instead: faster, but hard to steer and easily knocked over.
- **Inside-drifting bikes** cut into a curve; other vehicles swing outward first.
How long the boost lasts is the vehicle's Mini-turbo value. You can change it under **Rules**.

## Tricks and boosts | trick ramp half-pipe
Press trick just as you leave a ramp, and you get a boost when you land.
- [[Boost ramp]] and [[Half-pipe ramp]] are made for it.
- Other surfaces allow it when their "Tricks" switch is on.

## How items are chosen | odds probability chance place position
When you hit an item box, the game looks at your place and draws from a list made for it. The first place gets bananas and green shells; the last places get stars, Bullet Bills and golden mushrooms.
There are separate lists for players and for computer drivers. In every place, all chances add up to 200, so a value of 20 is 10%.
Some items have extra rules in the game's code: there's never more than one blue shell or lightning on its way, and they don't come right after the start.
Change the odds under **Rules**, or start from a ready set such as "Only shells". A single [[Item Box|item box]] can also be set to always give one thing.

## The camera behind you | camera distance height view angle field of view fov kart follow
**Rules > Camera** sets where the camera flies during a race: how far behind, how high, what it looks at and how much fits in the picture. The game has separate numbers for light, medium and heavy vehicles, for races, battles and missions, for 4:3 and wide screens, and for two players.
*Everywhere at once* moves all of them together. A wide view angle makes everything feel faster.

## Ghosts | rkg time trial replay staff ghost record watch input editor tas
**Live > Ghosts** lists the game's own ghosts, yours, and what else you open (.rkg).
- **Race against it** and **Watch it** start the real game with this ghost.
- **Time trial on the open track** lets you make one yourself. The run is kept.
- The rows show what was pressed at every moment. Drag to change it, or mark a part and copy, cut or smooth it. Afterwards, watch it: a changed ghost drives its buttons, wherever they lead.
- **Compare with another** shows where two runs part.
- A ghost can take the place of one of the game's own in your distribution.

## Objects that appear only sometimes | condition conditional random lot lap players engine class online le-code
Click an object and look at **Appears when**. It can depend on the number of players, the engine class, the kind of race and more. **By lot** lets each race draw one of several versions, for example a different shortcut every time.
- **Only what one race shows** makes the 3D view show just the objects of one situation.
- Conditions work in races and distributions of this studio and in LE-CODE mods. The plain game can't read them. The switch **Also in the plain game** decides what happens there.

## What an object does on one track | object behaviour hit spin explode squash collision box distance vanish objflow geohit
On an object's page, **What it does on this track** changes how that kind of object behaves: what happens to a kart that touches it, how large its solid shape is, and from how far away it's seen. A tree can explode, a car can be harmless. It holds for every object of that kind on this track, and other tracks stay as they are.

## New kinds of objects | new own custom object kind model number acts like goomba platform drive

A track can have objects the game never had. Under **Objects > Add an object > New kind of object** you give yours a name and a 3D model. Then you place it like any other.

- **Acts like nothing**: it stands there. Karts bump into it, or drive on it if you tick **Karts can drive on it**. Movements in the model that are named like the model play by themselves.
- **Acts like** an object of the game, say a Goomba: it walks and squashes the same way, with your model and your own reactions, next to normal Goombas. **New kind from it** on an object's page starts from there. About a quarter of the game's objects find their model by a name in the game's code: a new kind of those keeps their looks.
- What happens to karts and items that touch it is under **What it does on this track**.
- A mod in Rust can move, turn and hide it by its number: `objects::of_kind(700)`.

This works in the studio's test races and distributions, and with LE-CODE. The plain game and other mods don't read a track's own tables, so these objects aren't for them.

## New items | new own custom item items spring effect icon picture chance box
The game has 19 items. A distribution can have 235 more: open it, go to **Rules > New items** and click **New item**.
- **Picture**: your own (it becomes 64 by 64), or one of the game's. A few of those are for items Nintendo never finished.
- **What it does**: as many effects as you like, each with a target. *Jump* for yourself and *Banana spin* for the next one ahead make a nasty spring.
- **How often it comes up**: out of 100 item boxes, for each place. The game's own items share the rest. If new items together come to more than 100, they share it.
- The computer's drivers use new items too, unless you switch that off.

For anything these effects can't do, choose **From a mod** and give your effect a name. A mod in Rust then hears of it, once for each racer it's meant for, and can do whatever mods can:

`fn effect(&mut self, which: Effect, who: Racer, from: Racer, value: i32) { if which.is("Black hole") { … } }`

Mods hear of every use too: `item_used(who, 21)` for the first new item, 22 for the second. New items don't come out of boxes online, where others may not have them.

## Rules of one track | speed laps own items cpu difficulty camera le-code course.lex cannon
A track can bring its own rules. They work in races and distributions of this studio.
- **Track settings** have the speed of everyone and the number of laps, up to 127.
- **Items, vehicles, battles and camera of this track** opens the Rules page for this track alone.
- **Rules > Drivers** sets how fast the computer's drivers are, whether they wait for you, and how often they manage a drift or a trick. It works for one track or a whole distribution.
- **Cannons** can have kinds of their own, with their own speed and height.

## Falling and coming back | respawn lakitu fall
You fall when you touch a surface such as [[Fall boundary]] or [[Solid fall]], or drive through an area marked as one. Lakitu puts you back at the respawn point named by the checkpoint you're in.
If several respawn points are set for one place, the game takes the one the checkpoint names, so set them checkpoint by checkpoint.

## Battle arenas | battle balloon coin
Battle arenas have no laps, so checkpoints don't matter. They have a start position for each player and links between CPU points in all directions. The ten arenas are listed under Courses.
- An arena opens like any track, and **Race** starts a battle on it with two teams. **Battle for coins** switches from balloons to coins.
- Arenas can stand in a cup of your distribution between normal tracks. Each says for itself whether it's for balloons or coins.
- **Rules > Battles** has the time, the number of coins and the points for a hit, for every arena and every number of players.
- **New track > Arena** builds a whole arena from a few choices: starts, item boxes, coins, cover, and ways for the computer's drivers.

## Online play | wifi wiimmfi retro rewind
Nintendo closed its servers in 2014. Fan-run servers took over. Everyone in a room needs the same tracks in the same places, so changed tracks belong on your own distribution among friends, not in the normal rooms.
Changed vehicle values and item odds count as cheating in public rooms.

# The game's files

## File types | szs brres kmp kcl brstm brsar thp formats extension
- **.szs**: a packed folder. Tracks, vehicles, menus and most other things.
- **.brres**: models, textures and animations.
- **.kmp**: a track's layout. See [[How a track is made]].
- **.kcl**: a track's collision.
- **.brstm**: a song, loops included.
- **.brsar**: all sound effects and voices in one file. See [[Sound effects and voices]].
- **.bmg**: the texts of the game.
- **.tpl**: menu pictures.
- **.brlyt, .brlan, .brctr**: where things are on a menu screen, and how they move. See [[Changing the menus]].
- **.breff, .breft**: [[Particles|particle effects]] and their pictures.
- **.bfg, .bblm, .blight, .blmap, .bdof**: [[Fog|fog]], [[Glow (bloom)|glow]], [[Lights|lights]], light maps and depth blur.
- **.brfnt**: [[Letters|letters]].
- **.thp**: films, such as the ones behind the menus. See [[Your own videos]].
- **main.dol, StaticR.rel**: the program itself.
The studio opens these for you; you never have to unpack anything.

## Where things are | folders disc files
- **Race/Course**: all courses. A name ending in _d is the simpler version for split screen.
- **Race/Kart**: every character in every vehicle, one file each. See [[Vehicle and character files]].
- **Race/Common.szs**: items, shared objects, item odds, vehicle values.
- **Scene/UI**: the menus. The letter at the end is the language.
- **Scene/Model**: characters and vehicles as shown in the menus.
- **sound**: revo_kart.brsar with all effects; the folder strm has the songs.
- **thp**: films.

## Vehicle and character files | names codes kart bike
A file such as **la_bike-fk.szs** is read like this:
- The first letter is the size: **s**mall, **m**edium or **l**arge.
- The second part is the vehicle: **df** is the standard one, **a** to **e** are the other five.
- Then **kart** or **bike**, and the character's letters: fk is Funky Kong.
- **_red** and **_blue** are the team colours; **_2** and **_4** are simpler versions for more players.
To give a vehicle a new look everywhere, change its other versions too.

## Songs | brstm music loop last lap
A song is a .brstm file. It has an intro and a part that repeats for ever. Songs ending in _n are for normal laps, those ending in _f for the last lap, which is faster.
Add any song under **Sound**: the studio converts it, finds the length, and can make the fast last-lap version by itself.

## Sound effects and voices | brsar sfx engine voice
All effects, engine noises and voices are in one archive: sound/revo_kart.brsar. Under **Sound**, choose **Effects and voices** to hear each one and swap it for your own.
Sounds that belong together are loaded together. A replacement should be about as long as the original or shorter, since the game has little memory for them.
**How it's played** below a sound has its own numbers: how loud it is, its pitch, whether it comes from the left or right, how far it carries, how much its pitch bends when it rushes past, and which sounds stop first when too many play. Not every sound has all of them.
**Save as a file** writes a sound or song as wav, flac, mp3, m4a or brstm, to work on it in another program. The loop of a song is kept in wav and brstm.


## Colours of players in menus | highlight glow selection yellow blue p1 p2 cursor frame
The game marks what each player has chosen with a coloured, shining frame: yellow for player 1, blue for 2, red for 3, green for 4. **Changes**, **Colours** sets them. Each has three colours: the shine goes from the first to the second, and the third is the glow around it.

## Changing the menus | screens layout brlyt brlan brctr buttons text move picture interface hud
Open **Game files**, **Menus and pictures**, and pick a menu, such as the single-player ones or the race screen. You see it as the game draws it.
- **Screens** are the working parts: buttons, lists, windows. Drag one to move it. The game keeps separate places for widescreen and 4:3; both move together unless you say otherwise.
- **Double-click** a button to change how it looks: its pictures, colours, sizes and words.
- **Parts** lists every layout. You can add pictures and texts of your own, copy what is there, hide or delete things.
- Pick a **movement** at the top to see how something slides in or lights up. Its moments can be changed at the side.

The game looks for its own panes by name. Hide the ones you don't want rather than deleting them. Words are changed on the **Text** page, letters under **Letters** in the same list.

## Texts and languages | words translate language french spanish german names message
**Text** lists everything the game writes. Pick one and write your own.

The game comes in several languages, and the Wii (or Dolphin) decides which one is shown. American discs have English, Spanish and French, European ones five or more. A change counts for every language, so a new track name shows for everybody. To translate it, pick *Only French* or another language at the top: what you write there wins in that language.

## Letters | font brfnt typeface signs characters accents
**Game files**, **Menus and pictures**, **Letters** shows every sign the game can write. Replace one with a picture, or choose a typeface (.ttf or .otf) and draw all of them again. Signs the game doesn't have, such as ñ or Ж, can be added; after that they work in every text.
Words have only as much room as the menus give them, so narrow typefaces work best.

## Your own videos | thp film movie title intro ending mp4
**Game files**, **Videos** plays the title film, the moving pictures in the menus and the endings. Put any video or picture in the place of one; the studio cuts it to the size and speed the game expects. Any of them can be saved as .mp4 too.
Long videos make the distribution big: about 1 MB for every second.

## Your own code in the game: mods in Rust | rust mod code program compiler plugin hot reload script api crash
The **Code** page is for mods that change what the game does. They are written in Rust, a programming language. You need this only if you want to write mods or put them in. Everything else works without it.

- **What you need**: Rust from rustup.rs. The page tells you when it's missing.
- **Start**: make a mod from an example and tick it for test races. Start a race: the game runs right there on the page.
- **Change it while the game runs**: save, and the new version takes over within a moment. The race goes on.
- **Test drive**: a list of steps the studio does in the game by itself. It brings you to a checkpoint, hands out items, holds buttons and checks what happens. Turn on **After every change** and it runs again after each save.
- **When it crashes**: a mod that fails is switched off and the race goes on. The page shows what went wrong and in which line.
- **In a distribution**: tick it there too. Your friends need no Rust.

While mods are in, Dolphin runs with its **MMU** setting on, which the studio sets by itself. Cheat codes and mods can't be on at the same time.

## How distributions work inside | engine loader pulsar riivolution
The studio adds a small program of its own to the game. It draws the track browser, remembers what you chose and hands the right track, song and lap count to the game.
Everything else is the original game. The build uses the same way of loading changed files as Riivolution, which Dolphin supports by itself.
Track files keep a number for ever, so changing the order of cups doesn't need a full new build.
