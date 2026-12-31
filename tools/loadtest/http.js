// k6 HTTP 读路径/登录/同步基线脚本。
// 用法: k6 run -e BASE_URL=http://127.0.0.1:25597 -e USERS=50 -e VUS=20 -e DURATION=30s tools/loadtest/http.js
import http from 'k6/http';
import { check, sleep } from 'k6';

const baseUrl = (__ENV.BASE_URL || 'http://127.0.0.1:25597').replace(/\/$/, '');
const userCount = Number(__ENV.USERS || 20);
const password = __ENV.PASSWORD || 'loadtest-pass-123';
const runId = __ENV.RUN_ID || `${Date.now()}`;

export const options = {
  scenarios: {
    sync: {
      executor: 'ramping-vus',
      startVUs: 1,
      stages: [
        { duration: '5s', target: Number(__ENV.VUS || 10) },
        { duration: __ENV.DURATION || '30s', target: Number(__ENV.VUS || 10) },
        { duration: '3s', target: 0 },
      ],
    },
  },
  thresholds: {
    http_req_failed: ['rate<0.01'],
    http_req_duration: ['p(95)<300', 'p(99)<800'],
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
  const accounts = [];
  for (let i = 0; i < userCount; i++) {
    const username = `k6_${runId}_${i}`;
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
    if (!userId) continue;
    accounts.push({ userId, sessionId: login(userId) });
  }
  return { accounts };
}

export default function (data) {
  // k6 的 setup 返回值按 VU 传入 data，这里用 VU 序号取账号。
  const account = data.accounts[(__VU - 1) % data.accounts.length];
  if (!account || !account.sessionId) {
    sleep(1);
    return;
  }
  const cookie = `session_id=${account.sessionId}`;
  const headers = { Cookie: cookie };
  const ts = Date.now() - 60_000;

  const endpoints = [
    ['/auth/check_session', {}],
    ['/friend/list', {}],
    [`/message/user/after?timestamp=${ts}&after_id=0&limit=100`, {}],
    [`/message/group/after?timestamp=${ts}&after_id=0&limit=100`, {}],
    ['/message/changes?since=0&after_id=0&after_group=false&limit=100', {}],
  ];
  for (const [path] of endpoints) {
    const res = http.get(`${baseUrl}${path}`, { headers, tags: { name: path.split('?')[0] } });
    check(res, { 'status 200': (r) => r.status === 200 });
  }
  sleep(Number(__ENV.SLEEP || 0.2));
}
