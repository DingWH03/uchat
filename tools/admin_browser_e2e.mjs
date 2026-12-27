#!/usr/bin/env node
/**
 * 管理面板无依赖浏览器 E2E（Chrome DevTools Protocol）。
 *
 * 依赖：Node 22+（内置 WebSocket/fetch）、google-chrome-stable/chromium。
 * 环境变量：
 *   UCHAT_ADMIN_URL             默认 http://127.0.0.1:25600/admin/
 *   UCHAT_E2E_ADMIN_ID          管理员用户 ID
 *   UCHAT_E2E_ADMIN_PASSWORD    管理员密码
 *   UCHAT_E2E_CHROME            Chrome 可执行文件，默认 google-chrome-stable
 *   UCHAT_E2E_HEADLESS          默认 true（设为 false 可观察界面）
 */
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import net from 'node:net';

const adminUrl = process.env.UCHAT_ADMIN_URL || 'http://127.0.0.1:25600/admin/';
const adminId = process.env.UCHAT_E2E_ADMIN_ID;
const adminPassword = process.env.UCHAT_E2E_ADMIN_PASSWORD;
const chromeBin = process.env.UCHAT_E2E_CHROME || 'google-chrome-stable';
const headless = process.env.UCHAT_E2E_HEADLESS !== 'false';

if (!adminId || !adminPassword) {
  console.error('需要设置 UCHAT_E2E_ADMIN_ID 与 UCHAT_E2E_ADMIN_PASSWORD');
  process.exit(2);
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function waitForPort(host, port) {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once('error', (e) => {
      // 找一个空闲端口用于 Chrome 调试，而不是等待固定端口。
      const probe = net.createServer();
      probe.listen(0, host, () => {
        const { port: p } = probe.address();
        probe.close(() => resolve(p));
      });
      probe.on('error', reject);
    });
    server.listen(0, host, () => {
      const { port: p } = server.address();
      server.close(() => resolve(p));
    });
  });
}

async function waitForDevtools(port, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const resp = await fetch(`http://127.0.0.1:${port}/json/version`);
      if (resp.ok) return await resp.json();
    } catch (_) {
      // retry
    }
    await sleep(150);
  }
  throw new Error('等待 Chrome DevTools 端口超时');
}

class CdpClient {
  constructor(wsUrl) {
    this.nextId = 1;
    this.pending = new Map();
    this.events = [];
    this.ws = new WebSocket(wsUrl);
  }

  async connect() {
    await new Promise((resolve, reject) => {
      this.ws.addEventListener('open', resolve, { once: true });
      this.ws.addEventListener('error', reject, { once: true });
    });
    this.ws.addEventListener('message', (event) => {
      const msg = JSON.parse(String(event.data));
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message || JSON.stringify(msg.error)));
        else resolve(msg.result);
      } else if (msg.method) {
        this.events.push(msg);
      }
    });
  }

  send(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  async evaluate(expression, awaitPromise = true) {
    const result = await this.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise,
    });
    if (result.exceptionDetails) {
      throw new Error(`JS 执行失败: ${JSON.stringify(result.exceptionDetails)}`);
    }
    return result.result?.value;
  }

  async waitFor(expression, description, timeoutMs = 15000) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
      const value = await this.evaluate(`Boolean(${expression})`, false);
      if (value) return;
      await sleep(150);
    }
    const body = await this.evaluate('document.body ? document.body.innerText.slice(0, 500) : ""', false);
    throw new Error(`等待超时: ${description}\n页面文本: ${body}`);
  }

  close() {
    try { this.ws.close(); } catch (_) {}
  }
}

const userDataDir = mkdtempSync(join(tmpdir(), 'uchat-admin-e2e-'));
const debugPort = await waitForPort('127.0.0.1');
const chromeArgs = [
  `--remote-debugging-port=${debugPort}`,
  `--user-data-dir=${userDataDir}`,
  '--no-sandbox',
  '--disable-gpu',
  '--disable-dev-shm-usage',
  '--window-size=1280,900',
  'about:blank',
];
if (headless) chromeArgs.unshift('--headless=new');

const chrome = spawn(chromeBin, chromeArgs, { stdio: ['ignore', 'ignore', 'pipe'] });
let chromeErr = '';
chrome.stderr.on('data', (chunk) => { chromeErr += chunk.toString(); });

let cdp;
try {
  await waitForDevtools(debugPort);
  const targets = await (await fetch(`http://127.0.0.1:${debugPort}/json/list`)).json();
  const page = targets.find((t) => t.type === 'page') || targets[0];
  if (!page?.webSocketDebuggerUrl) throw new Error('未找到 Chrome page target');

  cdp = new CdpClient(page.webSocketDebuggerUrl);
  await cdp.connect();
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  await cdp.send('Network.enable');

  await cdp.send('Page.navigate', { url: adminUrl });
  await cdp.waitFor('document.querySelector("#login-form")', '加载登录页');
  await cdp.evaluate(`(() => {
    const id = document.querySelector('#login-userid');
    const pw = document.querySelector('#login-password');
    id.value = ${JSON.stringify(String(adminId))};
    pw.value = ${JSON.stringify(adminPassword)};
    id.dispatchEvent(new Event('input', { bubbles: true }));
    pw.dispatchEvent(new Event('input', { bubbles: true }));
    document.querySelector('#login-form').requestSubmit();
  })()`);
  await cdp.waitFor('!document.querySelector("#panel-view").classList.contains("hidden")', '管理员登录成功进入面板');
  await cdp.waitFor('document.querySelector("#stat-user-count").textContent !== "-"', '概览统计加载完成');

  // 用户管理 tab
  await cdp.evaluate('document.querySelector("[data-tab=users]").click()');
  await cdp.waitFor('!document.querySelector("#tab-users").classList.contains("hidden")', '切换到用户管理');

  // 私聊消息 tab
  await cdp.evaluate('document.querySelector("[data-tab=messages]").click()');
  await cdp.waitFor('!document.querySelector("#tab-messages").classList.contains("hidden")', '切换到私聊消息');
  await cdp.waitFor('!document.querySelector("#messages-body").textContent.includes("加载中")', '私聊消息加载完成');

  // 群聊消息 tab
  await cdp.evaluate('document.querySelector("[data-tab=group-messages]").click()');
  await cdp.waitFor('!document.querySelector("#tab-group-messages").classList.contains("hidden")', '切换到群聊消息');
  await cdp.waitFor('!document.querySelector("#group-messages-body").textContent.includes("加载中")', '群聊消息加载完成');

  // 校验无外部资源请求
  const external = cdp.events
    .filter((e) => e.method === 'Network.requestWillBeSent')
    .map((e) => e.params.request.url)
    .filter((url) => !url.startsWith(adminUrl) && !url.startsWith(new URL(adminUrl).origin) && !url.startsWith('about:'));
  if (external.length) throw new Error(`发现外部资源请求: ${external.join(', ')}`);

  // 退出登录回到登录页
  await cdp.evaluate('document.querySelector("#logout-btn").click()');
  await cdp.waitFor('!document.querySelector("#login-view").classList.contains("hidden")', '退出后返回登录页');

  console.log('admin browser E2E passed');
} catch (err) {
  console.error('admin browser E2E failed:', err);
  if (chromeErr) console.error('chrome stderr:', chromeErr.slice(-1000));
  process.exitCode = 1;
} finally {
  if (cdp) cdp.close();
  try { chrome.kill('SIGKILL'); } catch (_) {}
  await sleep(100);
  try { rmSync(userDataDir, { recursive: true, force: true }); } catch (_) {}
}
