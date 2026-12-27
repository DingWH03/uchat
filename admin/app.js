(() => {
  'use strict';

  const el = {
    loginView: document.getElementById('login-view'),
    panelView: document.getElementById('panel-view'),
    loginForm: document.getElementById('login-form'),
    loginUserid: document.getElementById('login-userid'),
    loginPassword: document.getElementById('login-password'),
    loginError: document.getElementById('login-error'),
    currentUser: document.getElementById('current-user'),
    refreshBtn: document.getElementById('refresh-btn'),
    logoutBtn: document.getElementById('logout-btn'),
    tabs: Array.from(document.querySelectorAll('.tab')),
    tabPanels: {
      overview: document.getElementById('tab-overview'),
      users: document.getElementById('tab-users'),
      messages: document.getElementById('tab-messages'),
      'group-messages': document.getElementById('tab-group-messages'),
    },
    toast: document.getElementById('toast'),
    statUserCount: document.getElementById('stat-user-count'),
    statOnlineUsers: document.getElementById('stat-online-users'),
    statOnlineSessions: document.getElementById('stat-online-sessions'),
    onlineList: document.getElementById('online-list'),
    userSearch: document.getElementById('user-search'),
    usersRefresh: document.getElementById('users-refresh'),
    usersBody: document.getElementById('users-body'),
    userDetail: document.getElementById('user-detail'),
    messageFilter: document.getElementById('message-filter'),
    messageScope: document.getElementById('message-scope'),
    messageUserId: document.getElementById('message-user-id'),
    messageLimit: document.getElementById('message-limit'),
    messagesBody: document.getElementById('messages-body'),
    messageDetail: document.getElementById('message-detail'),
    groupMessageLimit: document.getElementById('group-message-limit'),
    groupMessageFilter: document.getElementById('group-message-filter'),
    groupMessagesBody: document.getElementById('group-messages-body'),
    groupMessageDetail: document.getElementById('group-message-detail'),
  };

  const state = {
    tab: 'overview',
    users: [],
    sessions: new Map(),
    toastTimer: null,
  };

  function esc(value) {
    return String(value ?? '').replace(/[&<>"']/g, (ch) => ({
      '&': '&amp;',
      '<': '&lt;',
      '>': '&gt;',
      '"': '&quot;',
      "'": '&#39;',
    })[ch]);
  }

  function safeHttpUrl(value) {
    if (!value) return '';
    const url = String(value);
    return /^https?:\/\//i.test(url) ? url : '';
  }

  function formatTime(value) {
    if (value === null || value === undefined || value === '') return '-';
    const date = typeof value === 'number' ? new Date(value) : new Date(String(value));
    if (Number.isNaN(date.getTime())) return String(value);
    return date.toLocaleString('zh-CN', { hour12: false });
  }

  function normalizeRole(role) {
    const value = String(role || '').toLowerCase();
    if (value === 'admin') return 'Admin';
    if (value === 'invalid') return 'Invalid';
    return 'User';
  }

  function roleLabel(role) {
    switch (normalizeRole(role)) {
      case 'Admin': return '管理员';
      case 'Invalid': return '无效';
      default: return '普通用户';
    }
  }

  function showToast(message, type = 'info') {
    window.clearTimeout(state.toastTimer);
    el.toast.textContent = message;
    el.toast.className = `toast ${type === 'error' ? 'error' : type === 'success' ? 'success' : ''}`;
    state.toastTimer = window.setTimeout(() => {
      el.toast.className = 'toast hidden';
    }, 3200);
  }

  async function request(path, options = {}) {
    const headers = { ...(options.headers || {}) };
    let body = options.body;
    if (body !== undefined && typeof body !== 'string') {
      headers['Content-Type'] = 'application/json';
      body = JSON.stringify(body);
    }
    const response = await fetch(path, {
      credentials: 'same-origin',
      ...options,
      headers,
      body,
    });
    const text = await response.text();
    let payload = null;
    if (text) {
      try {
        payload = JSON.parse(text);
      } catch (_err) {
        throw new Error(`响应解析失败 (HTTP ${response.status})`);
      }
    }
    if (!response.ok || !payload || payload.status === false) {
      const error = new Error((payload && payload.message) || `请求失败 (HTTP ${response.status})`);
      error.status = response.status;
      throw error;
    }
    return payload.data;
  }

  function setLoginError(message) {
    if (!message) {
      el.loginError.textContent = '';
      el.loginError.classList.add('hidden');
      return;
    }
    el.loginError.textContent = message;
    el.loginError.classList.remove('hidden');
  }

  function showLogin(message = '') {
    el.panelView.classList.add('hidden');
    el.loginView.classList.remove('hidden');
    el.currentUser.classList.add('hidden');
    el.refreshBtn.classList.add('hidden');
    el.logoutBtn.classList.add('hidden');
    el.loginPassword.value = '';
    el.userDetail.classList.add('hidden');
    el.messageDetail.classList.add('hidden');
    setLoginError(message);
  }

  function showPanel() {
    el.loginView.classList.add('hidden');
    el.panelView.classList.remove('hidden');
    el.currentUser.textContent = '管理员';
    el.currentUser.classList.remove('hidden');
    el.refreshBtn.classList.remove('hidden');
    el.logoutBtn.classList.remove('hidden');
    setLoginError('');
    switchTab('overview');
  }

  function handleApiError(error, prefix) {
    if (error && error.status === 401) {
      showLogin('登录状态已失效，请重新登录');
      return;
    }
    showToast(`${prefix}: ${(error && error.message) || error}`, 'error');
  }

  function loadingRow(colspan, text = '加载中…') {
    return `<tr><td colspan="${colspan}" class="loading">${esc(text)}</td></tr>`;
  }

  function switchTab(tab) {
    state.tab = tab;
    el.tabs.forEach((button) => {
      button.classList.toggle('active', button.dataset.tab === tab);
    });
    Object.entries(el.tabPanels).forEach(([name, panel]) => {
      panel.classList.toggle('hidden', name !== tab);
    });
    reloadCurrentTab();
  }

  function reloadCurrentTab() {
    if (state.tab === 'overview') loadOverview();
    else if (state.tab === 'users') loadUsers();
    else if (state.tab === 'messages') loadMessages();
    else if (state.tab === 'group-messages') loadGroupMessages();
  }

  async function loadOverview() {
    el.onlineList.innerHTML = '<div class="loading">加载中…</div>';
    try {
      const [userCount, tree] = await Promise.all([
        request('/manager/user/count'),
        request('/manager/online/tree'),
      ]);
      const users = (tree && tree.users) || {};
      const entries = Object.entries(users)
        .map(([userId, sessions]) => ({
          userId: Number(userId),
          sessions: Array.isArray(sessions) ? sessions : [],
        }))
        .sort((a, b) => a.userId - b.userId);
      const sessionTotal = entries.reduce((sum, entry) => sum + entry.sessions.length, 0);

      el.statUserCount.textContent = String(userCount ?? '-');
      el.statOnlineUsers.textContent = String(entries.length);
      el.statOnlineSessions.textContent = String(sessionTotal);
      state.sessions.clear();

      if (!entries.length) {
        el.onlineList.innerHTML = '<div class="empty">当前没有在线用户</div>';
        return;
      }
      el.onlineList.innerHTML = entries.map((entry) => {
        const rows = entry.sessions.map((session, index) => {
          const key = `${entry.userId}:${index}`;
          state.sessions.set(key, session.session_id);
          return `
            <div class="session-row">
              <span class="session-id">会话 #${index + 1}</span>
              <span class="muted">IP: ${esc(session.ip || '-')}</span>
              <span class="muted">登录时间: ${esc(formatTime(session.created_at))}</span>
              <button class="btn btn-danger btn-sm" type="button"
                data-action="delete-session" data-session-key="${esc(key)}">移除会话</button>
            </div>`;
        }).join('');
        return `
          <div class="card online-card">
            <div class="online-head">
              <strong>用户 #${esc(entry.userId)}</strong>
              <span class="badge">${entry.sessions.length} 个会话</span>
            </div>
            ${rows}
          </div>`;
      }).join('');
    } catch (error) {
      el.onlineList.innerHTML = '';
      handleApiError(error, '加载在线状态失败');
    }
  }

  async function loadUsers() {
    el.usersBody.innerHTML = loadingRow(4);
    try {
      const users = await request('/manager/user/list');
      state.users = Array.isArray(users) ? users : [];
      renderUsers();
    } catch (error) {
      el.usersBody.innerHTML = '';
      handleApiError(error, '加载用户列表失败');
    }
  }

  function renderUsers() {
    const query = el.userSearch.value.trim().toLowerCase();
    const users = state.users.filter((user) => {
      if (!query) return true;
      return String(user.user_id).includes(query) ||
        String(user.username || '').toLowerCase().includes(query);
    });
    if (!users.length) {
      el.usersBody.innerHTML = '<tr><td colspan="4" class="empty">没有匹配的用户</td></tr>';
      return;
    }
    el.usersBody.innerHTML = users.map((user) => {
      const role = normalizeRole(user.role);
      const nextRole = role === 'Admin' ? 'User' : 'Admin';
      const badgeClass = role === 'Admin' ? 'badge-admin' : 'badge-user';
      return `
        <tr>
          <td>${esc(user.user_id)}</td>
          <td>${esc(user.username || '-')}</td>
          <td><span class="badge ${badgeClass}">${esc(roleLabel(role))}</span></td>
          <td>
            <div class="cell-actions">
              <button class="btn btn-sm" type="button" data-action="user-detail"
                data-user-id="${esc(user.user_id)}">详情</button>
              <button class="btn btn-sm" type="button" data-action="user-role"
                data-user-id="${esc(user.user_id)}" data-role="${nextRole}">
                ${role === 'Admin' ? '设为普通用户' : '设为管理员'}
              </button>
              <button class="btn btn-danger btn-sm" type="button" data-action="delete-user"
                data-user-id="${esc(user.user_id)}">删除</button>
            </div>
          </td>
        </tr>`;
    }).join('');
  }

  async function loadUserDetail(userId) {
    el.userDetail.classList.remove('hidden');
    el.userDetail.innerHTML = '<div class="loading">加载中…</div>';
    try {
      const [detail, friends] = await Promise.all([
        request(`/manager/user/detail?user_id=${encodeURIComponent(userId)}`),
        request(`/manager/user/friend?user_id=${encodeURIComponent(userId)}`),
      ]);
      const friendList = Array.isArray(friends) ? friends : [];
      const friendRows = friendList.length
        ? friendList.map((friend) => `
            <div class="session-row">
              <span>#${esc(friend.user_id)} ${esc(friend.username || '-')}</span>
              <button class="btn btn-danger btn-sm" type="button" data-action="delete-friend"
                data-user-id="${esc(userId)}" data-friend-id="${esc(friend.user_id)}">删除好友关系</button>
            </div>`).join('')
        : '<p class="muted">暂无好友</p>';
      const avatarUrl = safeHttpUrl(detail.avatar_url);
      el.userDetail.innerHTML = `
        <div class="online-head">
          <h3>用户详情 #${esc(detail.user_id)}</h3>
          <button class="btn btn-sm" type="button" data-action="close-card" data-target="user-detail">关闭</button>
        </div>
        <div class="detail-grid">
          <div><span>用户名</span>${esc(detail.username || '-')}</div>
          <div><span>角色</span>${esc(roleLabel(detail.role))}</div>
          <div><span>头像</span>${avatarUrl ? `<a href="${esc(avatarUrl)}" target="_blank" rel="noopener noreferrer">查看</a>` : '-'}</div>
        </div>
        <h3 style="margin-top:16px">好友列表</h3>
        ${friendRows}`;
    } catch (error) {
      el.userDetail.classList.add('hidden');
      handleApiError(error, '加载用户详情失败');
    }
  }

  async function changeRole(userId, role) {
    const label = role === 'Admin' ? '管理员' : '普通用户';
    if (!window.confirm(`确认将用户 #${userId} 设为${label}？`)) return;
    try {
      await request('/manager/user/role', {
        method: 'POST',
        body: { user_id: Number(userId), new_role: role },
      });
      showToast(`用户 #${userId} 已设为${label}`, 'success');
      await loadUsers();
      if (!el.userDetail.classList.contains('hidden')) await loadUserDetail(userId);
    } catch (error) {
      handleApiError(error, '修改角色失败');
    }
  }

  async function deleteUser(userId) {
    if (!window.confirm(`确认删除用户 #${userId}？该操作不可撤销。`)) return;
    try {
      await request(`/manager/user?user_id=${encodeURIComponent(userId)}`, { method: 'DELETE' });
      showToast(`用户 #${userId} 已删除`, 'success');
      el.userDetail.classList.add('hidden');
      await loadUsers();
    } catch (error) {
      handleApiError(error, '删除用户失败');
    }
  }

  async function deleteFriend(userId, friendId) {
    if (!window.confirm(`确认删除用户 #${userId} 与 #${friendId} 的好友关系？`)) return;
    try {
      await request(
        `/manager/user/friend?user_id=${encodeURIComponent(userId)}&friend_id=${encodeURIComponent(friendId)}`,
        { method: 'DELETE' },
      );
      showToast('好友关系已删除', 'success');
      await loadUserDetail(userId);
    } catch (error) {
      handleApiError(error, '删除好友关系失败');
    }
  }

  async function deleteSession(key) {
    const sessionId = state.sessions.get(key);
    if (!sessionId) return;
    if (!window.confirm('确认移除该会话？对应用户将需要重新登录。')) return;
    try {
      await request(`/manager/online/session?session_id=${encodeURIComponent(sessionId)}`, {
        method: 'DELETE',
      });
      showToast('会话已移除', 'success');
      await loadOverview();
    } catch (error) {
      handleApiError(error, '移除会话失败');
    }
  }

  async function loadMessages() {
    const scope = el.messageScope.value;
    const limit = Math.min(200, Math.max(1, Number(el.messageLimit.value) || 50));
    el.messageLimit.value = String(limit);
    let path;
    if (scope === 'user') {
      const userId = Number(el.messageUserId.value);
      if (!Number.isInteger(userId) || userId < 0) {
        showToast('请输入有效的用户 ID', 'error');
        return;
      }
      path = `/manager/message/privite/user?count=${limit}&offset=0&user_id=${userId}`;
    } else {
      path = `/manager/message/privite/recent?count=${limit}&offset=0`;
    }
    el.messagesBody.innerHTML = loadingRow(7);
    try {
      const messages = await request(path);
      renderMessages(Array.isArray(messages) ? messages : []);
    } catch (error) {
      el.messagesBody.innerHTML = '';
      handleApiError(error, '加载消息失败');
    }
  }

  function renderMessages(messages) {
    if (!messages.length) {
      el.messagesBody.innerHTML = '<tr><td colspan="7" class="empty">暂无消息</td></tr>';
      return;
    }
    el.messagesBody.innerHTML = messages.map((message) => `
      <tr>
        <td>${esc(message.id)}</td>
        <td>${esc(message.sender_username)} <span class="muted">#${esc(message.sender_id)}</span></td>
        <td>${esc(message.receiver_username)} <span class="muted">#${esc(message.receiver_id)}</span></td>
        <td>${esc(message.message_type)}</td>
        <td class="cell-preview" title="${esc(message.message_preview)}">${esc(message.message_preview)}</td>
        <td>${esc(formatTime(message.timestamp))}</td>
        <td>
          <div class="cell-actions">
            <button class="btn btn-sm" type="button" data-action="message-detail"
              data-message-id="${esc(message.id)}">查看</button>
            <button class="btn btn-danger btn-sm" type="button" data-action="delete-message"
              data-message-id="${esc(message.id)}">删除</button>
          </div>
        </td>
      </tr>`).join('');
  }

  async function loadMessageDetail(messageId) {
    el.messageDetail.classList.remove('hidden');
    el.messageDetail.innerHTML = '<div class="loading">加载中…</div>';
    try {
      const message = await request(
        `/manager/message/privite?message_id=${encodeURIComponent(messageId)}`,
      );
      el.messageDetail.innerHTML = `
        <div class="online-head">
          <h3>消息详情 #${esc(message.id)}</h3>
          <button class="btn btn-sm" type="button" data-action="close-card" data-target="message-detail">关闭</button>
        </div>
        <div class="detail-grid">
          <div><span>发送者</span>${esc(message.sender_username)} (#${esc(message.sender_id)})</div>
          <div><span>接收者</span>${esc(message.receiver_username)} (#${esc(message.receiver_id)})</div>
          <div><span>类型</span>${esc(message.message_type)}</div>
          <div><span>时间</span>${esc(formatTime(message.timestamp))}</div>
        </div>
        <pre class="detail-pre">${esc(message.message)}</pre>`;
    } catch (error) {
      el.messageDetail.classList.add('hidden');
      handleApiError(error, '加载消息详情失败');
    }
  }

  async function deleteMessage(messageId) {
    if (!window.confirm(`确认删除消息 #${messageId}？`)) return;
    try {
      await request(`/manager/message/privite?message_id=${encodeURIComponent(messageId)}`, {
        method: 'DELETE',
      });
      showToast(`消息 #${messageId} 已删除`, 'success');
      el.messageDetail.classList.add('hidden');
      await loadMessages();
    } catch (error) {
      handleApiError(error, '删除消息失败');
    }
  }


  async function loadGroupMessages() {
    const limit = Math.min(200, Math.max(1, Number(el.groupMessageLimit.value) || 50));
    el.groupMessageLimit.value = String(limit);
    el.groupMessagesBody.innerHTML = loadingRow(7);
    try {
      const messages = await request(`/manager/message/group/recent?count=${limit}&offset=0`);
      renderGroupMessages(Array.isArray(messages) ? messages : []);
    } catch (error) {
      el.groupMessagesBody.innerHTML = '';
      handleApiError(error, '加载群聊消息失败');
    }
  }

  function renderGroupMessages(messages) {
    if (!messages.length) {
      el.groupMessagesBody.innerHTML = '<tr><td colspan="7" class="empty">暂无群聊消息</td></tr>';
      return;
    }
    el.groupMessagesBody.innerHTML = messages.map((message) => `
      <tr>
        <td>${esc(message.id)}</td>
        <td>${esc(message.group_name)} <span class="muted">#${esc(message.group_id)}</span></td>
        <td>${esc(message.sender_username)} <span class="muted">#${esc(message.sender_id)}</span></td>
        <td>${esc(message.message_type)}</td>
        <td class="cell-preview" title="${esc(message.message_preview)}">${esc(message.message_preview)}</td>
        <td>${esc(formatTime(message.timestamp))}</td>
        <td>
          <div class="cell-actions">
            <button class="btn btn-sm" type="button" data-action="group-message-detail"
              data-message-id="${esc(message.id)}">查看</button>
            <button class="btn btn-danger btn-sm" type="button" data-action="delete-group-message"
              data-message-id="${esc(message.id)}">删除</button>
          </div>
        </td>
      </tr>`).join('');
  }

  async function loadGroupMessageDetail(messageId) {
    el.groupMessageDetail.classList.remove('hidden');
    el.groupMessageDetail.innerHTML = '<div class="loading">加载中…</div>';
    try {
      const message = await request(
        `/manager/message/group?message_id=${encodeURIComponent(messageId)}`,
      );
      el.groupMessageDetail.innerHTML = `
        <div class="online-head">
          <h3>群聊消息详情 #${esc(message.id)}</h3>
          <button class="btn btn-sm" type="button" data-action="close-card" data-target="group-message-detail">关闭</button>
        </div>
        <div class="detail-grid">
          <div><span>群组</span>${esc(message.group_name)} (#${esc(message.group_id)})</div>
          <div><span>发送者</span>${esc(message.sender_username)} (#${esc(message.sender_id)})</div>
          <div><span>类型</span>${esc(message.message_type)}</div>
          <div><span>时间</span>${esc(formatTime(message.timestamp))}</div>
        </div>
        <pre class="detail-pre">${esc(message.message)}</pre>`;
    } catch (error) {
      el.groupMessageDetail.classList.add('hidden');
      handleApiError(error, '加载群聊消息详情失败');
    }
  }

  async function deleteGroupMessage(messageId) {
    if (!window.confirm(`确认删除群聊消息 #${messageId}？`)) return;
    try {
      await request(`/manager/message/group?message_id=${encodeURIComponent(messageId)}`, {
        method: 'DELETE',
      });
      showToast(`群聊消息 #${messageId} 已删除`, 'success');
      el.groupMessageDetail.classList.add('hidden');
      await loadGroupMessages();
    } catch (error) {
      handleApiError(error, '删除群聊消息失败');
    }
  }

  el.loginForm.addEventListener('submit', async (event) => {
    event.preventDefault();
    const rawUserId = el.loginUserid.value.trim();
    if (!/^\d+$/.test(rawUserId)) {
      setLoginError('请输入数字用户 ID');
      return;
    }
    try {
      await request('/auth/login', {
        method: 'POST',
        body: { userid: Number(rawUserId), password: el.loginPassword.value },
      });
      el.loginPassword.value = '';
      showPanel();
    } catch (error) {
      setLoginError(`登录失败: ${error.message || error}`);
    }
  });

  el.tabs.forEach((button) => {
    button.addEventListener('click', () => switchTab(button.dataset.tab));
  });

  el.refreshBtn.addEventListener('click', () => reloadCurrentTab());
  el.logoutBtn.addEventListener('click', async () => {
    try {
      await request('/auth/logout', { method: 'POST' });
    } catch (_error) {
      // 会话可能已过期，仍返回登录页。
    }
    showLogin('已退出登录');
  });

  el.usersRefresh.addEventListener('click', () => loadUsers());
  el.userSearch.addEventListener('input', () => renderUsers());

  el.messageScope.addEventListener('change', () => {
    const needUser = el.messageScope.value === 'user';
    el.messageUserId.classList.toggle('hidden', !needUser);
    if (needUser) el.messageUserId.focus();
  });
  el.messageFilter.addEventListener('submit', (event) => {
    event.preventDefault();
    loadMessages();
  });
  el.groupMessageFilter.addEventListener('submit', (event) => {
    event.preventDefault();
    loadGroupMessages();
  });

  document.addEventListener('click', async (event) => {
    const button = event.target.closest('button[data-action]');
    if (!button) return;
    const action = button.dataset.action;
    switch (action) {
      case 'delete-session':
        await deleteSession(button.dataset.sessionKey);
        break;
      case 'user-detail':
        await loadUserDetail(Number(button.dataset.userId));
        break;
      case 'user-role':
        await changeRole(Number(button.dataset.userId), button.dataset.role);
        break;
      case 'delete-user':
        await deleteUser(Number(button.dataset.userId));
        break;
      case 'delete-friend':
        await deleteFriend(Number(button.dataset.userId), Number(button.dataset.friendId));
        break;
      case 'message-detail':
        await loadMessageDetail(Number(button.dataset.messageId));
        break;
      case 'delete-message':
        await deleteMessage(Number(button.dataset.messageId));
        break;
      case 'group-message-detail':
        await loadGroupMessageDetail(Number(button.dataset.messageId));
        break;
      case 'delete-group-message':
        await deleteGroupMessage(Number(button.dataset.messageId));
        break;
      case 'close-card': {
        const target = button.dataset.target;
        if (target === 'user-detail') el.userDetail.classList.add('hidden');
        if (target === 'message-detail') el.messageDetail.classList.add('hidden');
        if (target === 'group-message-detail') el.groupMessageDetail.classList.add('hidden');
        break;
      }
      default:
        break;
    }
  });

  async function init() {
    try {
      const role = await request('/auth/check_session');
      if (normalizeRole(role) === 'Admin') {
        showPanel();
      } else {
        showLogin(`当前账号角色为${roleLabel(role)}，需要管理员权限`);
      }
    } catch (error) {
      if (error && error.status === 401) {
        showLogin('');
      } else {
        showLogin(`无法连接服务端: ${(error && error.message) || error}`);
      }
    }
  }

  init();
})();
