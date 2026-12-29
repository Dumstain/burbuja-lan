# Capsules: teach Burbuja a game

*[En español](capsulas.md)*

[Burbuja LAN](https://burbujalan.com/en/) is a free program that puts friends' computers on one virtual LAN over the internet: a *bubble*. A capsule
is a small file that tells it how to play one game. **Most LAN games don't need one**: being in the same bubble is enough. Make one when people need
steps to follow, when the game has to be opened with arguments, or when it needs a server.

A capsule **never** brings games, cracks, keys, passes or game files. It never stands in for a license check, an online pass or an
anti-cheat. It never downloads anything.

There are three kinds:

| `kind` | What it is | Where it runs |
|---|---|---|
| [`recipe`](#a-recipe) | Only data: how to recognize the game, what steps to follow and what arguments to open it with | Nowhere: it has no code |
| [`server`](#a-server) | A server written in JavaScript, for games that looked for one on the internet, or to translate a protocol | On the PC of whoever opened the bubble, sealed off: no disk, no internet, no other programs |
| [`program`](#a-program) | Starts a server that the person **already has** on their PC | On the PC of whoever opened the bubble, like any program they open. That's why they pick the file and approve the command first |

The **host** is the PC the match runs on: the PC of whoever presses **Host** first, whether or not they opened the bubble. So write your steps with
`{host}` and not with "whoever opened the bubble". Only with a `server` or `program` capsule is the host always whoever opened the bubble, because
the server runs on their PC. Everybody else is a **guest**.

Whoever opened the bubble puts the capsule in it, and it's enough for that person to have it: Burbuja shows everyone else their steps. The others
need it installed for only three things: [going straight into the match](#straight-into-the-match), hosting with the arguments in `launch.host`,
and having [its ports](#ports) opened on their PC. You can [share it with everyone](#share-it) from the bubble.

This format works from Burbuja 0.1.2 on. Letting anyone host, and sharing the capsule from the bubble, work from 0.1.3 on.
`format = 2`, which adds [`launch.assist`](#an-emulator-in-one-click), works from 0.1.4 on.

## Make one

1. Create a folder. Put a file called `capsule.toml` in it.
2. Copy one of the three examples below and change it. They are complete: they work as they are. If you don't speak Spanish, leave out the
   `es` texts.
3. [Check it](#check-it). You are told which field is wrong, and why.
4. Zip the folder and change `.zip` to `.burbuja`.
5. Drop the file on Burbuja's window, or go to **Games → Capsules → Install**. On Linux with Wayland, only the button works.

**An AI can write it for you.** Give it this whole page ([as plain text](https://raw.githubusercontent.com/Dumstain/burbuja-lan/main/docs/capsules.md)):
everything it needs is here. Tell it what you know about the game: the name of its `.exe`, its Steam number, what its menus say, which ports it
uses and which arguments it accepts. Then run [`check-capsule`](#check-it) and paste back what it says, until there is nothing to fix. Try the
result with the real game before you share it: an AI can make up a port, and `check-capsule` can't know.

## A recipe

One file, `capsule.toml`:

```toml
format = 1
id = "my-game"                          # 2 to 40 lowercase letters, digits and hyphens
name = "My Game"                        # the game's name, as its store writes it
author = "Your name or nickname"
version = "1.0.0"
license = "MIT"
kind = "recipe"                         # recipe | server | program

[summary]                               # en or es; if you write only one, everybody reads that one
en = "Racing. Played over LAN from the game's own menu."
es = "Carreras. Se juega por LAN desde el menú del juego."

[game]                                  # how each PC recognizes it
executables = ["MyGame.exe"]
steam = []                              # Steam app numbers, like [550]

[network]
ports = ["udp/50001", "tcp/3074"]       # the ports the game uses, and no others
multicast = []                          # multicast groups it uses to find matches, like ["224.0.2.60"]

[launch]                                # extra arguments to open the game with
host = []
guest = []

[[steps]]                               # as many as you need, in order
who = "host"                            # host | guest | everyone
en = "Open the game, go to Multiplayer, LAN, and create the match."
es = "Abre el juego, entra a Multijugador, LAN, y crea la partida."

[[steps]]
who = "guest"
en = "Go to Multiplayer, LAN, and pick {host}'s match."
es = "Entra a Multijugador, LAN, y elige la partida de {host}."

[[steps]]
who = "guest"
en = "If it isn't on the list, choose Connect by IP and paste this address."
es = "Si no sale en la lista, elige Conectar por IP y pega esta dirección."
copy = "{host_ip}"                      # adds a button that copies it
```

- From `[game]` down, everything is optional: leave out what you don't need. The other two kinds take these same sections, plus one of their own.
- With `[game]`, Burbuja uses the capsule by itself when whoever opened the bubble picks that game. Without it, they pick the capsule in
  **Games → Capsules** and press **Use in my bubble**.
- Keep the first seven keys above every `[section]`. In TOML, a key belongs to the last `[section]` before it.

## A server

Two files. The first one, `capsule.toml`:

```toml
format = 1
id = "my-server"
name = "My Game"
author = "Your name or nickname"
version = "1.0.0"
license = "MIT"
kind = "server"

[summary]
en = "Brings a small server that tells the game who is in the room."
es = "Trae un servidor pequeño que le dice al juego quién está en la sala."

[game]
executables = ["MyGame.exe"]

[server]
file = "server.js"
listen = ["udp/27900", "tcp/28900"]     # the only ports your server gets
memory_mb = 64                          # 16 to 256

[[steps]]
who = "everyone"
en = "In the game's settings, paste this address as the server."
es = "En los ajustes del juego, pega esta dirección como servidor."
copy = "{host_ip}"
```

The second one, `server.js`:

```js
// UDP: every message arrives on its own. from = {ip, port}; data = Uint8Array
udp.onMessage(27900, (from, data) => {
  if (text.fromBytes(data).trim() !== "who") return;     // ignore what you don't understand
  const names = room.people().map(person => person.name);
  udp.send(27900, from, text.toBytes(names.join(", ")));
});

// TCP: one conn for each connection. conn.from = {ip, port}
tcp.onConnection(28900, conn => {
  conn.onData(data => conn.send(data));                  // sends back whatever arrives
  conn.onClose(() => log("someone left"));
});

// The room, and timers
room.onChange(people => log("in the room:", people.length));
const stop = every(60000, () => log("still running"));   // stop() ends it; after(ms, f) runs only once
```

This is everything your script can use, on top of plain JavaScript:

| Call | What it does |
|---|---|
| `udp.onMessage(port, (from, data) => {})` | Runs for each message that reaches that port |
| `udp.send(port, to, data)` | Sends from that port to `to`, an `{ip, port}` |
| `tcp.onConnection(port, conn => {})` | Runs when someone connects to that port |
| `conn.from` | Who it is: `{ip, port}` |
| `conn.onData(data => {})` | Runs when bytes arrive. TCP can split or join your messages: put them back together yourself |
| `conn.onClose(() => {})` | Runs when the other side hangs up, not when you do |
| `conn.send(data)`, `conn.close()` | Sends; hangs up |
| `room.people()` | Everyone in the bubble: `[{name, ip, host}]`. `host` is `true` for the host |
| `room.onChange(people => {})` | Runs when someone enters or leaves |
| `text.toBytes(string)`, `text.fromBytes(data)` | From text to bytes and back, in UTF-8 |
| `every(ms, f)`, `after(ms, f)` | Runs `f` again and again, or once. Both return a function that stops it |
| `log(...)` | Writes a line that the host sees in **How to play**, under **What the server says** |

- **It runs while the bubble is using the capsule.** Burbuja opens the `listen` ports on the host's PC: don't repeat them in `network.ports`, which is
  for the ports of the game itself.
- **Data is always a `Uint8Array`**, both what arrives and what you send. To read numbers from it, use `new DataView(data.buffer)`.
- **There is no** `fetch`, `require`, `import`, `process`, `console`, `setTimeout`, `Buffer` or `TextEncoder`, and it can't read files, not even the
  ones in the capsule. The script is one plain file, not a module. `async` functions and promises work.
- **`port` is always one of the `listen` ports.** Any other one is an error. Each port keeps only the last function you give it.
- **It can only send inside the bubble.** Over TCP it can answer whoever connects, but it can't connect to anyone.
- **The host's own game counts too.** Its messages come from the host's address in the bubble, so you can pass that address on to the guests. To the
  host's PC, your script can only answer a program that spoke first.
- **To send to everyone**, use `{ip: "255.255.255.255", port}`. It reaches each person in the room and, on the host's PC, only the UDP ports
  written in `network.ports`.

There is a longer example with comments, a text chat, in [`hello`](../crates/capsulas/ejemplos/hello/).

**Limits.** They are far above what a game uses:

| What | How much |
|---|---|
| One UDP message | 8 KB. A bigger one is an error |
| One `conn.send` | 256 KB. A bigger one is an error |
| Waiting to go out on one connection | 1 MB. With more, it's closed |
| Everything it sends | 2 MB per second, with bursts of 4 MB. A message to everyone counts once per person |
| Messages to everyone | 300 per second, with bursts of 600 |
| Calls to `udp`, `conn`, `log` and timers | 5,000 per second |
| Open connections | 64, and 8 per person |
| Timers | 256 at a time, from 10 ms to one day |
| One function | 2 seconds of processor. Waiting behind a heavy game doesn't count, but it has to finish within 30 seconds, or 15 if it never gets a turn |
| All your functions together | 30% of one core over time. Short bursts are fine |
| Memory | `memory_mb`: from 16 to 256, or 64 if you don't write it |

If it sends too much, UDP messages are dropped and TCP connections are closed. If one of your functions fails, the log says why and where, and the
server keeps going. If it runs out of time, processor or memory, it starts again; the third time in a row it stays off and the host is told.
A script that fails while loading doesn't start again.

## A program

One file, `capsule.toml`:

```toml
format = 1
id = "my-game-server"
name = "My Game"
author = "Your name or nickname"
version = "1.0.0"
license = "MIT"
kind = "program"

[summary]
en = "Starts the community server that you already have on your PC."
es = "Enciende el servidor de la comunidad que ya tienes en tu PC."

[game]
executables = ["MyGame.exe"]

[program]
name = { en = "Community server", es = "Servidor de la comunidad" }
files = ["mp_server.py"]                # file names the person can pick
run_with = "python"                     # python | java | node | dotnet; leave it out if the file opens on its own
args = ["--host", "{my_ip}"]            # one item per argument
ready = "Listening"                     # optional: text it prints once it works

[network]
ports = ["tcp/28960"]                   # where that server listens

[launch]
guest = ["+connect", "{host_ip}:28960"]

[[steps]]
who = "host"
en = "Wait for the server to be ready. Then open the game and join it at this address."
es = "Espera a que el servidor esté listo. Luego abre el juego y entra en esta dirección."
copy = "{host_ip}:28960"

[[steps]]
who = "guest"
en = "Press Join {host}'s match. If the game was already open, join it at this address."
es = "Toca Entrar a la partida de {host}. Si el juego ya estaba abierto, entra en esta dirección."
copy = "{host_ip}:28960"
```

- **The person is in charge.** They pick the file, see the exact command and say yes. Burbuja asks again only if your `[program]` section or
  the files in the capsule change.
- **It opens in the file's own folder**, without a terminal: nobody can type into it, so whatever it asks for goes in `args` or in its own settings
  file. It doesn't open if it needs administrator rights. When the bubble closes, so does the program, with everything it opened.
- **`files` lists real programs**: an `.exe` or, on Linux, also `.x86_64`, `.x86`, `.bin`, `.appimage` or no extension. Never `.bat`, `.cmd` or
  `.ps1`: they go through a terminal that reads the arguments again. Never a tool that comes with Windows.
- **For a script, use `run_with`**, and don't list `python.exe` or `java.exe` in `files`. `python` opens `.py` and `.pyz`; `java`, `.jar`; `node`,
  `.js`, `.mjs` and `.cjs`; `dotnet`, `.dll`. It has to be installed and in the `PATH`.
- **Write the server's ports in `network.ports`.** If it runs on Python, Java, Node or .NET, nobody can reach it without them until the host
  opens them by hand: [the Shield](#ports) takes those for work tools. It does the same with a program you have just compiled, in `target/release` or
  `bin/Debug`, and keeps that one closed even if you write its ports: copy it to another folder to try it, or open it by hand in the Shield.
- **`ready` is any piece of what it prints**, with the same capitals. Until it shows up, people read “Server starting…”. Without `ready`, it counts as
  ready after one second.

## Every key

An unknown key is an error, so a typo never goes unnoticed. Errors count from 0: `steps[1].en` is the second step.

| Key | Required | What goes in it |
|---|---|---|
| `format` | yes | `1`, or `2` if you use `launch.assist` or `by_hand`. A Burbuja older than 0.1.4 only installs the ones with `1` |
| `id` | yes | 2 to 40 lowercase letters without accents, digits and hyphens, with no hyphen at either end. See [The `id`](#the-id) |
| `name` | yes | The game's name, up to 60 characters. If whoever opened the bubble uses the capsule before picking a game, each PC looks for the game by this name |
| `author` | yes | Who made the capsule, not the game. Up to 60 characters. If it is signed as Burbuja, people are told it doesn't come with Burbuja |
| `version` | yes | The capsule's. Up to 20 letters, digits, dots and hyphens, like `1.0.0` |
| `license` | yes | The capsule's. Up to 40 characters, like `MIT` |
| `kind` | yes | `recipe`, `server` or `program` |
| `summary` | yes | What it's for, in `en`, `es` or both. Up to 400 characters each |
| `game.executables` | | Up to 20 file names, without a folder. Capitals don't matter. If it has another name on Linux, list both: that's how everyone finds theirs |
| `game.steam` | | Up to 20 Steam app numbers, without quotes. It's the number in the address of the game's store page |
| `network.ports` | | Up to 32, like `udp/50001` or `tcp/3074`. One port per item: there are no ranges. See [Ports](#ports) |
| `network.multicast` | | Up to 8 multicast addresses, like `224.0.2.60`. Not `224.0.0.x` or `239.255.255.250`: those belong to the system |
| `launch.host`, `launch.guest` | | Up to 30 arguments each, one per item. Up to 300 characters each |
| `launch.assist` | | `dolphin-netplay`. Only in a recipe with `format = 2`, and without `launch.host` or `launch.guest`. See [An emulator in one click](#an-emulator-in-one-click) |
| `steps` | | Up to 30. Each one has `who`, its text in `en`, `es` or both (up to 400 characters) and, if you want, `copy` (up to 200). With `launch.assist`, `by_hand = true` on the ones that say how to do it by hand |
| `server.file` | in a server | The `.js` file in the capsule |
| `server.listen` | in a server | 1 to 16 ports, with the same rules as `network.ports` |
| `server.memory_mb` | | From 16 to 256. If it's missing, 64 |
| `program.name` | in a program | What the person reads, in `en`, `es` or both. Up to 60 characters |
| `program.files` | in a program | 1 to 10 file names |
| `program.run_with` | | `python`, `java`, `node` or `dotnet` |
| `program.args` | | Up to 30, like the ones in `launch` |
| `program.ready` | | Up to 100 characters |

Every text goes on a single line. Between double quotes, TOML reads `\` as something else: write Windows paths between single quotes, like
`'maps\arena.map'`.

If you don't write someone's language, they read the English or, if there isn't any, the Spanish. Other two-letter languages are accepted, but
Burbuja only speaks those two for now.

### Placeholders

| Write | What comes out |
|---|---|
| `{host}` | The host's name |
| `{host_ip}` | The host's address in the bubble |
| `{my_name}` | The name of the person who is reading the step or opening the game |
| `{my_ip}` | That person's address in the bubble |
| `{network}` | The bubble's network, like `192.168.213.0/24` |

They work in the text and the `copy` of `steps`, in `launch` and in `program.args`, where `{my_name}` and `{my_ip}` are the host's. In those
places, any other `{` or `}` is an error when you install it, not a surprise when you play. In arguments, names keep only letters, digits, spaces,
`.`, `_` and `-`, so that nobody's name can give orders to a game. If nothing is left, it's `player`.

While nobody is hosting, `{host}` and `{host_ip}` are those of whoever opened the bubble.

### Straight into the match

If `launch.guest` has `{host_ip}` in it, the guests' button says **Join …'s match**, with the name of whoever is hosting, and their game opens
already connected:

```toml
[launch]
guest = ["+connect", "{host_ip}:28960"]
```

In a recipe, that button lights up when the host's game is listening on one of the ports in `network.ports`, or as soon as it's seen running if you
wrote none. In the other two kinds, when the server is ready. After a minute it lights up anyway: that's the wait if the host doesn't have the
capsule. Some games listen before the match exists: if yours does, say so in the step. If your capsule doesn't join directly, the ports aren't
checked: it's enough that the host's game is seen running.

If you write `launch.host`, people become the host the moment the game opens. Anyone who already has it open has to close it first, and Burbuja
tells them so.

This only works for guests who have the capsule installed too: arguments never come from someone else's PC. Burbuja tells the ones who don't
have it, and gives them a button to ask whoever opened the bubble for it. Always write how to get in by hand as well: Epic doesn't let arguments
through, Steam asks before using them, and a game that was already open doesn't get them.

### An emulator in one click

An emulator doesn't always have an argument to open its room or to join one. With `launch.assist`, Burbuja does it: it opens the emulator each person
already has, and presses its netplay buttons for them.

```toml
format = 2

[launch]
assist = "dolphin-netplay"
```

- **The capsule only names it.** What gets pressed, and in which program, lives inside Burbuja. That's why it takes no `host` or `guest`: Burbuja writes the
  arguments too.
- **`dolphin-netplay`** is Dolphin's netplay, for GameCube and Wii. The host presses **Host**, picks their game's file the first time and, once everyone
  is in, presses **Start**. The others press **Join …'s match** and are in the room. It's the only one for now.
- **The path and the name of that file never leave each person's PC**, and the capsule doesn't see them.
- **In `[game]`, write the emulator**, not the game: only `executables`, and only `Dolphin.exe`, `dolphin-emu` or `dolphin.AppImage`. And in `network.ports` the port of its room: `udp/2626` in Dolphin.
- **Write how to do it by hand as well.** If the emulator asks something, or its windows have changed, Burbuja stops and your steps are what's left.
  Put `by_hand = true` on the ones that say how: then only those are shown.
- **If you already had one with `format = 1`**, keep the same `id`. Anyone with an older Burbuja stays with theirs and joins the same room by hand.

There is a complete one in [`gamecube-dolphin`](../crates/capsulas/ejemplos/gamecube-dolphin/capsule.toml).

### Ports

Burbuja's Shield keeps the PC closed. The ports in `network.ports` get opened, on the PC of anyone who has the capsule, for **whatever program is
listening there**, even if it was already open. Burbuja can't tell if it's a game. System services stay closed, and so do the work tools it
knows, such as the most common databases. Java, Python, Node, .NET and Mono do get opened, because games like Minecraft run on them. So **ask
only for the ports the game uses**. Whatever stays closed can be opened by hand in the Shield.

Some can't be asked for: the ones the Shield always keeps closed, such as shared files (445) and remote desktop (3389), and `udp/28790`, which
is Burbuja's own.

### The `id`

Installing a capsule replaces the one you had with the same `id`. Keep yours when you publish a new version.

`blur`, `cod4`, `left-4-dead-2`, `minecraft-java` and `warcraft-iii` are taken: they come with Burbuja. A capsule with one of them won't install.
To improve one of the five, propose a change to its file in
[`crates/capsulas/incluidas/`](../crates/capsulas/incluidas/). They are also good recipes to start from, with another `id`:
[Blur](../crates/capsulas/incluidas/blur/capsule.toml), [Call of Duty 4](../crates/capsulas/incluidas/cod4/capsule.toml),
[Left 4 Dead 2](../crates/capsulas/incluidas/left-4-dead-2/capsule.toml), [Minecraft](../crates/capsulas/incluidas/minecraft-java/capsule.toml) and
[Warcraft III](../crates/capsulas/incluidas/warcraft-iii/capsule.toml).

If two capsules are for the same game, the Steam number beats the file name, and the one you installed beats the one that came with Burbuja.
The one already in your bubble stays, if it's for that game too.

## Check it

`check-capsule` reads a folder or a `.burbuja` file. If something is wrong, it says which field and what it expected, like
`network.ports[1]: must look like udp/50001 or tcp/3074`. It stops at the first problem: fix it and run it again.

If everything is right, it shows what the capsule asks for, and the steps and arguments as the host and a guest would see them. The names and
addresses are made up, and what a step copies is in brackets. If the capsule has a server, it also starts it, sealed off, on 127.0.0.1, and shows
what it logs: talk to it from the same PC, and press Ctrl+C to finish. It never opens the program of a `program` capsule.

It doesn't come with Burbuja. You need [Rust](https://rustup.rs) ([how to set it up](../CONTRIBUTING.md#in-english)) and the repository:

```sh
git clone https://github.com/Dumstain/burbuja-lan
cd burbuja-lan
cargo run -p capsulas --bin check-capsule -- path/to/my-game
```

**Without Rust**, just install it: Burbuja does the same check. If something is wrong, it says what, and installs nothing.

Then try it for real. Open your bubble, pick your capsule in **Games → Capsules** and press **Use in my bubble**. As long as nobody else is hosting,
**How to play** shows you the host's steps. A guest's steps are seen by whoever enters your bubble, or by you with `check-capsule`. If you install a
new version while the bubble is using the old one, press **Take out of the bubble** and use it again.

## Share it

**With the people in your bubble**, it takes one button: use the capsule, open **How to play** and press **Share with everyone**. Whoever doesn't
have it, or has another version, gets it as an invitation, and so does anyone who enters later. Both PCs need Burbuja 0.1.3 or newer, and the
capsule can't be over 250 KB zipped. The ones that come with Burbuja don't have that button: everyone already has them.

**With anyone else**, send the `.burbuja` file like any other file. They install it the same way you did.

Either way, before installing, Burbuja shows who made it, what it does and what it asks for, and nothing installs by itself. There is no such thing
as a “safe capsule” seal: install only the ones from people you trust.

To have it included in Burbuja, propose it in the [repository](https://github.com/Dumstain/burbuja-lan) ([how to help](../CONTRIBUTING.md#in-english)).

What fits in a `.burbuja` file:

- 2 MB zipped, 8 MB unzipped and 64 files, in folders no more than 2 levels deep. `capsule.toml`, up to 64 KB, goes at the top or inside the only
  folder in the zip.
- Only `toml`, `js`, `json`, `md`, `txt`, `png`, `jpg`, `jpeg`, `webp`, `svg`, `csv` and a file called `LICENSE`. Save text as UTF-8. Burbuja only
  uses `capsule.toml` and the server's script: anything else is for whoever opens the zip.
- File names with unaccented letters, digits, spaces, dots, hyphens, underscores and parentheses. No hidden files, such as `.git` or `.DS_Store`,
  no links and no passwords.
