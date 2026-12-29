<p align="center"><img src="docs/imagenes/sala-noche-en.png" width="820" alt="A bubble with four friends inside, floating on the sea at night"></p>

# Burbuja LAN

**Your LAN games, now over the internet.** Burbuja (Spanish for *bubble*) is a free, open-source program that puts your friends' computers on
one virtual LAN. Open your bubble, send a link, and play. No accounts and no router setup. For Windows and Linux.

[Download](https://burbujalan.com/en/) · [Español](README.md)

Guides: [play LAN games online](https://burbujalan.com/en/play-lan-games-online) · [Hamachi and Radmin VPN alternative](https://burbujalan.com/en/hamachi-alternative) · [Minecraft](https://burbujalan.com/en/minecraft-lan-over-internet) ·
[Left 4 Dead 2](https://burbujalan.com/en/left-4-dead-2-lan) · [Warcraft III](https://burbujalan.com/en/warcraft-3-lan) · [Blur](https://burbujalan.com/en/blur-lan-pc)

## How to use it

1. **Open your bubble.** It's one button. Your computer becomes the meeting point.
2. **Send the link.** Friends who already have Burbuja open it and they're in; the same link tells everyone else how to get it. Anyone with the link gets in
   without knocking while your bubble is open: send it privately. Friends you've already added can be dragged inside.
3. **Start the game.** Pick one in your bubble: whoever presses **Host** first creates the match, whether or not they opened the bubble. If the game has a LAN
   or local network mode, the match shows up by itself for everyone else.

<p align="center"><img src="docs/imagenes/casa-en.webp" width="820" alt="Someone clicks “Open my bubble”, the bubble grows and three friends come in: one is dragged inside, another arrives on her own, and the last one is let in when she knocks"></p>

When you open or enter a bubble your system asks for permission: it's to create a network adapter and let it through the firewall. A small
helper does it and lasts as long as the bubble; the adapter and its rules go away when you leave. On Windows the adapter's driver (Wintun)
stays installed; it goes when you [remove Burbuja](#removing-it). On Linux it asks for your password, and may remember it for a few minutes.

## Which computers it runs on

64-bit Windows 10 and 11 (x64). x86_64 Linux with glibc 2.35 or newer: Ubuntu 22.04, Debian 12, Mint 21 or later. There is no Mac or ARM
version.

On Linux, install it with one of these two commands, in the folder where your download is:

```
sudo apt install ./burbuja-lan.deb                                        # Ubuntu, Debian, Mint
tar xzf burbuja-lan.tar.gz && cd burbuja-lan && sudo ./instalar.sh        # other distributions
```

The `.tar.gz` doesn't install dependencies: you need OpenGL/EGL, libxkbcommon, ALSA, pkexec (polkit) and X11 or Wayland.

## It's for people you trust

Computers connect directly to each other. That's why it's fast, and why you should know this:

- **Your IP address isn't public.** Burbuja never shows or publishes it, and it isn't in your number or your links. Only the people in a bubble with you could
  find it out; your other friends can't.
- **Your connection can be Fast or Hidden.** Out of the box it's Fast: direct whenever possible, or through Burbuja's lighthouse if that way is quicker. On
  "Hidden, sometimes slower" nobody in the bubble can find out your IP: everything goes through a lighthouse, a public computer on the internet. Burbuja uses
  the one that suits you both best, so sometimes it's almost as quick as Fast, and sometimes slower. Choose it under **You**, before you enter.
- **The lighthouse also introduces the computers.** It sees their addresses, never what they send: every connection is encrypted and the lighthouse doesn't have the key. If
  two computers can't connect directly, what they send goes through it, with more lag, or through the computer of whoever opened the bubble, who could read it.
- **The Shield decides what can be reached on your PC.** Your games get through, and so does what you open once you're inside. Everything else stays closed:
  whatever was already open, shared folders, remote desktop, databases, services. You can see the whole list and open what's missing.
- **The ports a capsule asks for are opened for whatever program is listening there,** even if it was already open. System services stay closed, and so do the work
  tools Burbuja knows, such as the most common databases; Java, Python, Node, .NET and Mono do get opened, because games run on them. Only install capsules
  from people you trust.

There are no accounts and no analytics. The only things of ours on the internet, besides the website, are a service that hands out temporary passes for Cloudflare's lighthouse
(Burbuja uses it only when two computers can't connect directly, and never on Hidden) and, when it's switched on, a lighthouse with its directory, used alongside the public ones. Neither keeps your IP. So that friends can find you by your number, a public directory keeps your key and the lighthouse you use;
never your name or your IP. Like any internet service, the lighthouse and the directory see the IP you connect from, even with your connection on Hidden. Who gets your name,
your avatar and your photo, and what else can be known about you: [privacy](docs/privacidad.md#in-english).

## Games

It works with games that have a LAN mode, a local network mode or direct IP connections. Burbuja doesn't include games and doesn't get around the ones that only
work with their company's servers. Burbuja isn't affiliated with the companies behind the games; their names belong to their owners.

Does the game need something else? That's what **capsules** are for. The community makes them: a file with the instructions, a small server that runs sealed off
on the PC of whoever opened the bubble, or a way to start a server that person already has, if they approve it. Some take you straight into your friend's match
with one tap, and the one for [GameCube and Wii](https://github.com/Dumstain/burbuja-lan/releases/download/v0.1.4/gamecube-wii-dolphin.burbuja)
opens everyone's Dolphin and sets up the room for you. Whoever opened the bubble can share the one in use with everyone at once, and each person decides whether to install it.
[How to make one](docs/capsules.md).

It's a young program. Blur, Digimon Rumble Arena 2 (in Dolphin) and God of War: Ascension (in Ascension-R) have already been played between two homes; many other
games haven't been tried that way yet. If the match doesn't show up,
close the game and open it again with the bubble already open. If the game accepts an IP, click your friend and copy "Their address here". In the **Shield**, "Test the network" tells you who can hear you.
Still nothing? [Tell us](https://github.com/Dumstain/burbuja-lan/issues).

## Windows says it doesn't recognize the app

Burbuja isn't signed: signing costs money every year. In the blue dialog, choose "More info" and then "Run anyway". To check that your file is the one built here,
every release has its SHA-256 and a GitHub provenance attestation:

```
gh attestation verify Burbuja-LAN.exe --repo Dumstain/burbuja-lan
```

If Smart App Control is on in Windows 11, it won't let the app open.

## New versions

When there is one, Burbuja tells you. If you choose "Update", it downloads it, checks that it's the one we published, and switches to it by itself. On
Linux, or if you didn't keep it in the Start menu, that button takes you to the website. You can turn the notice off in **You**.

## Removing it

On Windows: **You → More settings → Remove Burbuja from this PC**, or Installed apps. Deleting the file you downloaded by hand removes neither the Start menu
entry nor the adapter's driver.

On Linux: `sudo apt remove burbuja-lan`, or `sudo sh /usr/local/share/doc/burbuja-lan/instalar.sh --quitar` if you installed from the `.tar.gz`.

What goes, what stays, and what to do if that button isn't there: [removing Burbuja](docs/quitar.md#in-english).

## Under the hood

Rust, a single executable. Networking is [iroh](https://iroh.computer) (encrypted QUIC, computer to computer); the virtual adapter is Wintun on Windows and TUN on
Linux; the scene is OpenGL with its own shaders. The interface always runs without privileges: only a small helper has them, it lasts as long as the bubble and it
never touches the internet.

- [The design documents, and where to start](docs/README.md) (in Spanish)
- [How to help](CONTRIBUTING.md#in-english): build, test and send a change
- [How to report a security problem](SECURITY.md#in-english)

```
cargo test --workspace
cargo run --release -p app
```

On Linux, first install the libraries listed in `herramientas/linux-dependencias.sh`.

## License

[MIT](LICENSE). The typeface is Commissioner (OFL). On Windows it includes an unmodified `wintun.dll` by WireGuard LLC under its own license. The remaining licenses
ship with every release in `LICENCIAS.txt`.
