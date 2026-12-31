// k6 WebSocket 私聊发送基线脚本（协议 v4 二进制帧）。
// 用法: k6 run -e BASE_URL=http://127.0.0.1:25597 -e USERS=20 -e VUS=10 -e DURATION=30s tools/loadtest/ws.js
import http from 'k6/http';
import ws from 'k6/ws';
import { check, sleep } from 'k6';
import { Counter } from 'k6/metrics';

const baseUrl = (__ENV.BASE_URL || 'http://127.0.0.1:25597').replace(/\/$/, '');
const wsUrl = baseUrl.replace(/^http/, 'ws') + '/auth/ws';
const userCount = Math.max(2, Number(__ENV.USERS || 2));
const password = __ENV.PASSWORD || 'loadtest-pass-123';
const runId = __ENV.RUN_ID || `${Date.now()}`;
const acks = new Counter('uchat_ws_acks');

export const options = {
  scenarios: {
    send: {
      executor: 'ramping-vus',
      startVUs: 1,
      stages: [
        { duration: '5s', target: Number(__ENV.VUS || 2) },
        { duration: __ENV.DURATION || '20s', target: Number(__ENV.VUS || 2) },
        { duration: '2s', target: 0 },
      ],
    },
  },
  thresholds: {
    checks: ['rate>0.99'],
    http_req_failed: ['rate<0.01'],
    uchat_ws_acks: ['count>0'],
  },
};

function login(userId) {
  const res = http.post(
    `${baseUrl}/auth/login`,
    JSON.stringify({ userid: userId, password }),
    { headers: { 'Content-Type': 'application/json' }, tags: { name: 'login' } },
  );
  check(res, { 'login 200': (r) => r.status === 200 });
  const setCookie = res.headers['Set-Cookie'] || res.headers['set-cookie'] || '';
  const match = /session_id=([^;]+)/.exec(setCookie);
  return match ? match[1] : '';
}

export function setup() {
  const users = [];
  for (let i = 0; i < userCount; i++) {
    const username = `k6ws_${runId}_${i}`;
    const reg = http.post(
      `${baseUrl}/auth/register`,
      JSON.stringify({ username, password }),
      { headers: { 'Content-Type': 'application/json' }, tags: { name: 'register' } },
    );
    check(reg, { 'register 200': (r) => r.status === 200 });
    let userId = 0;
    try {
      userId = JSON.parse(reg.body).data;
    } catch (_) {}
    if (userId) users.push({ userId, sessionId: login(userId) });
  }
  return { users };
}

function encodeFrame(clientId, receiver, message) {
  const msg = new TextEncoder().encode(message);
  const payloadLen = 8 + 4 + 4 + msg.length + 1; // client_id + receiver + len + msg + reply flag(0)
  const frameLen = 11 + payloadLen;
  const buf = new ArrayBuffer(frameLen);
  const view = new DataView(buf);
  const bytes = new Uint8Array(buf);
  bytes[0] = 0x49; // 'I'
  bytes[1] = 0x4d; // 'M'
  bytes[2] = 4;    // protocol v4
  bytes[3] = 0;    // C2S
  bytes[4] = 0;    // SendMessage kind
  view.setUint16(5, 0, false);
  view.setUint32(7, payloadLen, false);
  let off = 11;
  view.setBigUint64(off, BigInt(clientId), false);
  off += 8;
  view.setUint32(off, receiver, false);
  off += 4;
  view.setUint32(off, msg.length, false);
  off += 4;
  bytes.set(msg, off);
  off += msg.length;
  bytes[off] = 0; // no reply_to
  return buf;
}

export default function (data) {
  const idx = (__VU - 1) % data.users.length;
  const me = data.users[idx];
  const peer = data.users[(idx + 1) % data.users.length];
  if (!me || !peer || !me.sessionId) {
    sleep(1);
    return;
  }
  const res = ws.connect(wsUrl, { headers: { Cookie: `session_id=${me.sessionId}` } }, (socket) => {
    let seq = 0;
    socket.on('open', () => {
      socket.setInterval(() => {
        seq += 1;
        const clientId = BigInt(Date.now()) * 1024n + BigInt(__VU * 1000 + (seq % 1000));
        const text = `loadtest ${seq} from ${me.userId} to ${peer.userId}`;
        socket.sendBinary(encodeFrame(clientId, peer.userId, text));
      }, Number(__ENV.INTERVAL_MS || 1000));
      socket.setTimeout(() => {
        socket.close();
      }, Number(__ENV.MAX_MS || 20000));
    });
    socket.on('binaryMessage', (buf) => {
      if (typeof buf === 'string') return;
      const bytes = buf instanceof ArrayBuffer
        ? new Uint8Array(buf)
        : new Uint8Array(buf.buffer || buf);
      if (bytes.length > 11 && bytes[4] === 5) {
        acks.add(1);
      }
    });
    socket.on('error', () => {});
  });
  check(res, { 'ws upgraded': (r) => r && r.status === 101 });
  sleep(1);
}
