import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

/// 最小中英文资源。以中文文案作为源 key，英文 locale 下查表替换；
/// 未提供英文翻译的条目自动回退到中文。
class AppLocalizations {
  final Locale locale;

  const AppLocalizations(this.locale);

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations) ??
        const AppLocalizations(Locale('zh'));
  }

  bool get isEnglish => locale.languageCode == 'en';

  String tr(String source) {
    if (!isEnglish) return source;
    return _english[source] ?? source;
  }

  static const Map<String, String> _english = {
    '会话': 'Chats',
    '同步': 'Sync',
    '重试': 'Retry',
    '无法连接服务器，请检查服务器地址与网络': 'Cannot reach server; check server URL and network',
    '服务器地址格式非法': 'Invalid server URL format',
    '服务器地址不能为空': 'Server URL cannot be empty',
    '客户端与服务器版本不兼容': 'Client and server versions are incompatible',
    '复制': 'Copy',
    '已复制到剪贴板': 'Copied to clipboard',
    '暂无会话，去通讯录开始聊天吧': 'No conversations yet. Go to Contacts to start chatting.',
    '通讯录': 'Contacts',
    '好友': 'Friends',
    '群组': 'Groups',
    '好友申请': 'Friend requests',
    '添加': 'Add',
    '暂无好友': 'No friends yet',
    '查看资料': 'View profile',
    '删除好友': 'Remove friend',
    '暂无群组': 'No groups yet',
    '群管理': 'Group management',
    '暂无好友申请': 'No friend requests',
    '拒绝': 'Reject',
    '同意': 'Accept',
    '已添加好友': 'Friend added',
    '操作失败': 'Operation failed',
    '取消': 'Cancel',
    '删除': 'Delete',
    '加载用户资料失败': 'Failed to load profile',
    '添加好友': 'Add friend',
    '用户 ID': 'User ID',
    '好友申请已发送': 'Friend request sent',
    '发送申请': 'Send request',
    '加载好友列表失败': 'Failed to load contacts',
    '创建群组': 'Create group',
    '群组名称': 'Group name',
    '选择成员': 'Select members',
    '暂无好友可选': 'No friends available',
    '请输入群组名称': 'Please enter a group name',
    '创建失败': 'Create failed',
    '创建': 'Create',
    '加载群成员失败': 'Failed to load group members',
    '我的角色': 'My role',
    '改名': 'Rename',
    '修改群名称': 'Change group name',
    '保存': 'Save',
    '修改失败': 'Update failed',
    '暂无成员': 'No members',
    '取消管理员': 'Revoke admin',
    '设为管理员': 'Make admin',
    '设置角色失败': 'Failed to set role',
    '移出群聊': 'Remove from group',
    '移除失败': 'Remove failed',
    '关闭': 'Close',
    '发送文件/图片': 'Send file/image',
    '本地文件路径': 'Local file path',
    '发送': 'Send',
    '加载历史消息失败': 'Failed to load history',
    '发送失败': 'Send failed',
    '发送媒体失败': 'Failed to send media',
    '群聊': 'Group chat',
    '私聊': 'Private chat',
    '暂无消息': 'No messages',
    '用户': 'User',
    '输入消息...': 'Type a message...',
    '登录': 'Log in',
    '注册': 'Register',
    '没有账号？注册': 'No account? Register',
    '已有账号？登录': 'Already have an account? Log in',
    '密码': 'Password',
    '用户名': 'Username',
    '服务器设置': 'Server settings',
    '初始化客户端失败': 'Failed to initialize client',
    '客户端尚未就绪，请稍候或检查服务器设置':
        'Client not ready yet, please wait or check server settings',
    '请输入有效的用户 ID': 'Please enter a valid user ID',
    '我的': 'Profile',
    '正在连接服务器…': 'Connecting to server…',
    '连接已断开，正在自动重连…': 'Connection lost, reconnecting automatically…',
    '登录状态已失效，请重新登录': 'Session expired, please log in again',
    '与服务器的连接已断开': 'Disconnected from server',
    '修改用户名': 'Change username',
    '用户名已更新': 'Username updated',
    '上传头像': 'Upload avatar',
    '本地图片路径（PNG/JPEG/WebP，≤2MiB）': 'Local image path (PNG/JPEG/WebP, ≤2MiB)',
    '上传': 'Upload',
    '头像已更新': 'Avatar updated',
    '上传头像失败': 'Failed to upload avatar',
    '修改密码': 'Change password',
    '旧密码': 'Current password',
    '新密码': 'New password',
    '密码已修改': 'Password changed',
    '确定': 'OK',
    '更换头像': 'Change avatar',
    '退出登录': 'Log out',
    '保存失败': 'Save failed',
    '服务器地址': 'Server URL',
    '文件': 'File',
    '语言': 'Language',
    '中文': 'Chinese',
    '英文': 'English',
    '确认删除好友': 'Remove friend',
    '注册成功，用户 ID': 'Registered, user ID',
    '请使用该用户 ID 登录。': 'Please log in with this user ID.',
    '编辑': 'Edit',
    '撤回': 'Recall',
    '编辑消息': 'Edit message',
    '确认撤回这条消息？': 'Recall this message?',
    '消息已撤回': 'Message recalled',
    '正在输入…': 'typing…',
    '新消息': 'New message',
    '收到图片': 'Received an image',
    '已编辑': 'edited',
    '你正在输入…': 'You are typing…',
    '诊断日志': 'Diagnostics log',
    '日志文件尚未生成': 'Log file is not available yet',
    '暂无日志': 'No logs yet',
    '回复': 'Reply',
    '我': 'Me',
    '有人@你': 'Someone mentioned you',
    '群公告': 'Group announcement',
    '修改群公告': 'Edit group announcement',
    '输入群公告': 'Enter group announcement',
    '公告': 'Announcement',
    '搜索消息': 'Search messages',
    '输入关键字搜索本地消息...': 'Search local messages...',
    '输入关键字开始搜索': 'Type a keyword to search',
    '未找到匹配消息': 'No matching messages',
    '加入群聊': 'Join group',
    '群组 ID': 'Group ID',
    '请输入有效的群组 ID': 'Please enter a valid group ID',
    '申请已提交': 'Request submitted',
    '待审批申请': 'Pending requests',
    '视频': 'Video',
    '语音': 'Voice',
    '上传中...': 'Uploading...',
    '取消上传': 'Cancel upload',
    '文件超过 25 MiB 限制': 'File exceeds the 25 MiB limit',
    '已加入发送队列': 'Queued for sending',
    '多选': 'Select',
    '已选择': 'Selected',
    '转发': 'Forward',
    '选择转发目标': 'Select forward targets',
    '表情回应': 'React',
    '收藏': 'Favorite',
    '已收藏': 'Favorited',
    '取消收藏': 'Remove favorite',
    '置顶': 'Pin',
    '取消置顶': 'Unpin',
    '置顶消息': 'Pinned messages',
    '消息免打扰': 'Mute notifications',
    '取消免打扰': 'Unmute',
    '1小时': '1 hour',
    '8小时': '8 hours',
    '24小时': '24 hours',
    '永久': 'Forever',
    '设备管理': 'Devices',
    '当前设备': 'Current device',
    '下线': 'Sign out',
    '通知设置': 'Notification settings',
    '推送通知': 'Push notifications',
    '免打扰': 'Do not disturb',
    '群文件': 'Group files',
    '全员禁言': 'Mute all members',
    '禁言': 'Mute',
    '解除禁言': 'Unmute',
    '收藏夹': 'Favorites',
    '服务端搜索': 'Server search',
    '搜索当前会话': 'Search this conversation',
    '输入关键字搜索服务器...': 'Search messages on server...',
    '加载更多': 'Load more',
    '保存设置': 'Save settings',
    '已置顶': 'Pinned',
    '已取消置顶': 'Unpinned',
    '设置已保存': 'Settings saved',
    '加载失败': 'Failed to load',
    '暂无数据': 'No data',
    '确认转发': 'Forward',
    '请选择至少一个目标': 'Please select at least one target',
    '已转发': 'Forwarded',
    '暂无收藏': 'No favorites yet',
    '暂无置顶消息': 'No pinned messages',
    '暂无群文件': 'No group files',
    '7天': '7 days',
  };
}

extension AppLocalizationsContext on BuildContext {
  String tr(String source) => AppLocalizations.of(this).tr(source);
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  bool isSupported(Locale locale) =>
      locale.languageCode == 'zh' || locale.languageCode == 'en';

  @override
  Future<AppLocalizations> load(Locale locale) =>
      SynchronousFuture(AppLocalizations(locale));

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}
