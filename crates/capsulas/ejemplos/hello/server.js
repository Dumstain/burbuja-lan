// Runs on the host's PC. There is no fetch, no files and no modules here: just what this example uses.

// 1. UDP: every packet arrives on its own. `from` is {ip, port} and `data` is a Uint8Array.
//    Many old games look for matches this way: they shout a question and the server answers.
udp.onMessage(47800, (from, data) => {
  if (text.fromBytes(data).trim() !== "who") return; // ignore whatever you don't understand
  const names = room.people().map(person => person.name);
  udp.send(47800, from, text.toBytes(names.join(", ")));
});

// 2. TCP: one open connection per person. This chat repeats to everyone what each person writes.
const connected = new Set();

tcp.onConnection(47800, conn => {
  const person = room.people().find(p => p.ip === conn.from.ip);
  const name = person ? person.name : "someone";
  let line = "";

  connected.add(conn);
  say(`* ${name} joined`);

  conn.onData(data => {
    // TCP doesn't respect your messages: they can arrive stuck together or in pieces. Collect until the line break.
    line += text.fromBytes(data);
    if (line.length > 2000) return conn.close(); // never store what others send without a limit
    const parts = line.split("\n");
    line = parts.pop();
    for (const part of parts) say(`${name}: ${part.trim()}`);
  });
  conn.onClose(() => {
    connected.delete(conn);
    say(`* ${name} left`);
  });
});

function say(phrase) {
  log(phrase); // shows up in "How to play", on the host's PC
  const data = text.toBytes(phrase + "\n");
  for (const conn of connected) conn.send(data);
}

// 3. Timers: every(ms, f) repeats and after(ms, f) runs once. Both return a function that stops them.
every(60_000, () => log(`${connected.size} in the chat`));

// 4. The room tells you when someone enters or leaves.
room.onChange(people => log(`in the room: ${people.map(p => p.name).join(", ")}`));
