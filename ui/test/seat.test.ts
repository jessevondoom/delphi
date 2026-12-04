// The driver seat, the console's half (`specs/136` §3.2, 136-A1): what both connections claim, a refusal that ends the console,
// no resend after a close, and the words.
import test from 'node:test';
import assert from 'node:assert/strict';
import net from 'node:net';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Rpc } from '../src/rpc.ts';
import { Seat, heldAtStartText, nowOpenText, seatRefusal, NO_SEAT_NOTICE } from '../src/seat.ts';

type Seen = { method: string; params: any };
/** A stand-in daemon. `answer` decides each request: a result, an error, or `drop` to close the connection unanswered. */
function fakeDaemon(answer: (m: Seen, n: number) => any) {
  const path = join(mkdtempSync(join(tmpdir(), 'dl-seat-')), 'f.sock');
  const seen: Seen[] = [];
  let connections = 0;
  const server = net.createServer((s) => {
    connections++;
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let i;
      while ((i = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, i)); buf = buf.slice(i + 1);
        seen.push({ method: m.method, params: m.params });
        const a = answer({ method: m.method, params: m.params }, seen.length);
        if (a === 'drop') { s.destroy(); return; }
        s.write(JSON.stringify({ jsonrpc: '2.0', id: m.id, ...(a?.error ? { error: a.error } : { result: a ?? {} }) }) + '\n');
      }
    });
    s.on('error', () => {});
  }).listen(path);
  return { path, seen, server, connections: () => connections, hellos: () => seen.filter((m) => m.method === 'hello').map((m) => m.params) };
}
const granted = (m: Seen) => m.method === 'auth.issue' ? { token: 't' } : m.method === 'hello' ? (m.params.driver ? { seat: { instance: m.params.driver.instance, generation: 1 }, instance: 'd'.repeat(32) } : {}) : { mission_id: 'm' };
const until = async (cond: () => boolean, ms = 8000) => { const end = Date.now() + ms; while (!cond()) { if (Date.now() > end) throw new Error('timed out'); await new Promise((r) => setTimeout(r, 20)); } };

// specs/136 AC-8 (the UI's half): both connections send `driver`, as one instance; the second carries the generation and the
// daemon the first was told; `take` goes with the first claim only. A connection attached without a seat sends none.
test('specs 136 AC-8: both console connections claim the seat as one instance, take on the first claim only', async () => {
  const d = fakeDaemon(granted);
  const seat = new Seat(true, 'ttys003');
  const cmd = await Rpc.connect(d.path);
  await cmd.attachAsConsole(seat, 'command');
  const ev = await Rpc.connect(d.path);
  await ev.attachAsConsole(seat, 'events');
  const other = await Rpc.connect(d.path);
  await other.attachAsConsole();
  const [first, second, third] = d.hellos();
  assert.equal(seat.instance.length, 32);
  assert.deepEqual(first.driver, { instance: seat.instance, role: 'command', tty: 'ttys003', take: true });
  assert.deepEqual(second.driver, { instance: seat.instance, role: 'events', tty: 'ttys003', generation: 1, daemon: 'd'.repeat(32) });
  assert.equal(third.driver, undefined, 'no seat, no driver');
  cmd.close(); ev.close(); other.close(); d.server.close();
});

// specs/136 AC-9 and AC-5 (the UI's half): a reconnect presents the instance and generation and never `take`; a refusal there stops
// `keepAlive` for good and is reported, so the console can restore the terminal and exit 4.
test('specs 136 AC-9: a seat refusal on reconnect stops the retries and is reported', async () => {
  let refuse = false;
  const d = fakeDaemon((m) => {
    if (m.method === 'hello' && refuse) return { error: { code: -32010, message: 'held', data: { reason: 'driver_seat_held', tty: 'ttys007', since: '2026-12-03T09:20:00Z' } } };
    if (m.method === 'settings.set') { refuse = true; return 'drop'; }
    return granted(m);
  });
  const seat = new Seat(true, 'ttys003');
  const cmd = await Rpc.connect(d.path);
  await cmd.attachAsConsole(seat, 'command');
  cmd.keepAlive(async () => { await cmd.attachAsConsole(seat, 'command'); });
  const refused = new Promise<any>((ok) => cmd.once('refused', ok));
  // F5: the request in flight when the connection closed is failed, not resent after the reconnect.
  await assert.rejects(cmd.call('settings.set', {}), (e: any) => /closed/.test(e.message));
  const e = await refused;
  assert.deepEqual(seatRefusal(e), { kind: 'held', tty: 'ttys007', since: '2026-12-03T09:20:00Z' });
  const reconnect = d.hellos()[1];
  assert.equal(reconnect.driver.generation, 1);
  assert.equal(reconnect.driver.take, undefined, 'a reconnect never sends take');
  const before = d.connections();
  await new Promise((r) => setTimeout(r, 1500));
  assert.equal(d.connections(), before, 'no retry after a refusal');
  assert.equal(d.seen.filter((m) => m.method === 'settings.set').length, 1, 'never resent');
  cmd.close(); d.server.close();
});

// specs/136 136-A1 F5: a crash of the connection (not a take) is reconnected and admitted; what was in flight is not sent again.
test('specs 136 F5: after a reconnect, nothing sent before the close is sent again', async () => {
  let drops = 0;
  const d = fakeDaemon((m) => (m.method === 'task.submit' && drops++ === 0 ? 'drop' : granted(m)));
  const seat = new Seat(false, 'ttys003');
  const cmd = await Rpc.connect(d.path);
  await cmd.attachAsConsole(seat, 'command');
  let restored = 0;
  cmd.keepAlive(async () => { await cmd.attachAsConsole(seat, 'command'); restored++; });
  await assert.rejects(cmd.call('task.submit', { prompt: 'hi' }));
  await until(() => restored === 1);
  await cmd.call('session.ping', {});
  assert.deepEqual(d.seen.map((m) => m.method).filter((m) => m !== 'auth.issue'), ['hello', 'task.submit', 'hello', 'session.ping']);
  cmd.close(); d.server.close();
});

// specs/136 §3.2 item 9 and AC-15: the words, and the reply without `seat` from an older daemon.
test('specs 136 AC-3 and AC-15: the refusal words, and an older daemon that keeps no seat', () => {
  const now = new Date('2026-12-03T12:00:00Z');
  const held = { kind: 'held' as const, tty: 'ttys003', since: '2026-12-03T09:14:00Z' };
  assert.equal(heldAtStartText('research', held, 'delphi --workspace research --take', now), 'A console is already open for "research" on ttys003 (since 09:14). Use that one, or take it over here with: delphi --workspace research --take. To watch without typing, use the desktop app.');
  assert.equal(nowOpenText('research', { ...held, tty: 'ttys007', since: '2026-12-03T09:20:00Z' }, now), 'The console for "research" is now open on ttys007 (since 09:20). This one has stopped.');
  assert.match(nowOpenText('re\u001b[2Jsearch', { ...held, since: '2026-12-01T09:20:00Z' }, now), /^The console for "re\[2Jsearch" is now open on ttys003 \(since 2026-12-01 09:20\)/);
  assert.equal(seatRefusal({ code: -32601 }), null);
  const seat = new Seat(false, '');
  assert.equal(seat.accept({ protocol_version: 1 }), false);
  assert.equal(seat.keeps, false);
  assert.match(NO_SEAT_NOTICE, /^this daemon keeps no driver seat; another console may be open/);
});
