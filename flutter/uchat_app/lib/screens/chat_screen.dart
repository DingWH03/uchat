import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/services.dart';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import '../widgets/message_bubble.dart';
import 'server_search_screen.dart';

class ChatScreen extends ConsumerStatefulWidget {
  final int peerId;
  final String peerName;
  final bool isGroup;
  final String? avatarPath;

  const ChatScreen({
    super.key,
    required this.peerId,
    required this.peerName,
    required this.isGroup,
    this.avatarPath,
  });

  @override
  ConsumerState<ChatScreen> createState() => _ChatScreenState();
}

class _ChatScreenState extends ConsumerState<ChatScreen> {
  final _messageController = TextEditingController();
  final _scrollController = ScrollController();
  List<ChatMessageDto> _messages = [];
  Map<int, String> _memberNames = {};
  int? _myUserId;
  bool _loading = true;
  bool _loadingMore = false;
  bool _sending = false;
  bool _uploading = false;
  bool _uploadCancelling = false;
  BigInt? _uploadId;
  int _uploadSent = 0;
  int _uploadTotal = 0;
  String? _error;
  ChatMessageDto? _replyTarget;
  String? _announcement;
  bool _muteAll = false;
  bool _muted = false;
  List<ChatMessageDto> _pinned = [];
  final Set<BigInt> _pinnedIds = {};
  Map<BigInt, List<ReactionGroupItem>> _reactions = {};
  bool _selecting = false;
  final Set<BigInt> _selectedIds = {};
  DateTime? _lastTypingSent;
  final Map<int, Timer> _typingTimers = {};
  final Set<int> _typingUsers = {};
  ProviderContainer? _container;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _container = ProviderScope.containerOf(context, listen: false);
  }

  @override
  void initState() {
    super.initState();
    _scrollController.addListener(_onScroll);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        ref.read(activeChatProvider.notifier).state = (
          peerId: widget.peerId,
          isGroup: widget.isGroup,
        );
      }
    });
    _loadInitial();
  }

  void _notifyTyping() {
    final now = DateTime.now();
    if (_lastTypingSent != null &&
        now.difference(_lastTypingSent!).inSeconds < 2) {
      return;
    }
    _lastTypingSent = now;
    ref
        .read(chatRepositoryProvider)
        .sendTyping(widget.peerId, widget.isGroup)
        .catchError((_) {});
  }

  void _onScroll() {
    if (_scrollController.position.pixels <=
            _scrollController.position.minScrollExtent + 40 &&
        !_loadingMore &&
        _messages.isNotEmpty) {
      _loadMore();
    }
  }

  Future<void> _loadInitial() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final repo = ref.read(chatRepositoryProvider);
      final state = await repo.getStateSnapshot();
      final messages = await repo.openConversation(
        widget.peerId,
        widget.isGroup,
      );
      final names = <int, String>{};
      String? announcement;
      var muteAll = false;
      if (widget.isGroup) {
        try {
          final members = await repo.getGroupMembersDetail(widget.peerId);
          for (final member in members) {
            names[member.userId] = member.username;
          }
        } catch (_) {
          // 成员名获取失败时退回显示用户 ID。
        }
        try {
          final info = await repo.getGroupInfo(widget.peerId);
          announcement = info.announcement;
          muteAll = info.muteAll;
        } catch (_) {
          // 群公告获取失败不影响聊天。
        }
      }
      var reactions = <BigInt, List<ReactionGroupItem>>{};
      var pinned = <ChatMessageDto>[];
      var muted = false;
      try {
        reactions = await repo.listConversationReactions(
          widget.peerId,
          widget.isGroup,
        );
      } catch (_) {}
      try {
        pinned = await repo.listPinnedMessages(widget.peerId, widget.isGroup);
      } catch (_) {}
      try {
        muted = (await repo.getConversationMute(
          widget.peerId,
          widget.isGroup,
        )).muted;
      } catch (_) {}
      if (mounted) {
        setState(() {
          _myUserId = state.userId;
          _messages = messages;
          _memberNames = names;
          _announcement = announcement;
          _muteAll = muteAll;
          _reactions = reactions;
          _pinned = pinned;
          _pinnedIds
            ..clear()
            ..addAll(pinned.map((m) => m.messageId));
          _muted = muted;
          _loading = false;
        });
        _scrollToBottom();
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _error = e.toString();
          _loading = false;
        });
      }
    }
  }

  Future<void> _loadMore() async {
    if (_messages.isEmpty) return;
    setState(() => _loadingMore = true);
    try {
      final oldest = _messages.first;
      final older = await ref
          .read(chatRepositoryProvider)
          .queryLocalMessages(
            peerId: widget.peerId,
            isGroup: widget.isGroup,
            beforeTs: oldest.timestamp.toInt(),
            beforeId: oldest.messageId,
            limit: 30,
          );
      if (mounted && older.isNotEmpty) {
        setState(() => _messages = [...older, ..._messages]);
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载历史消息失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loadingMore = false);
    }
  }

  Future<void> _sendMessage() async {
    final text = _messageController.text.trim();
    if (text.isEmpty || _myUserId == null || _sending || _uploading) return;

    _messageController.clear();
    final replyTarget = _replyTarget;
    final mentions = _extractMentions(text);

    final optimistic = ChatMessageDto(
      messageId: BigInt.from(DateTime.now().microsecondsSinceEpoch * 1000),
      senderId: _myUserId!,
      message: text,
      timestamp: DateTime.now().millisecondsSinceEpoch,
      messageType: 'text',
      replyToMessageId: replyTarget?.messageId,
      mentions: Uint32List.fromList(mentions),
    );

    setState(() {
      _sending = true;
      _replyTarget = null;
      _messages = [..._messages, optimistic];
    });
    _scrollToBottom();

    try {
      final repo = ref.read(chatRepositoryProvider);
      if (widget.isGroup) {
        await repo.sendGroupMessage(
          widget.peerId,
          text,
          replyToMessageId: replyTarget?.messageId,
          mentions: mentions,
        );
      } else {
        await repo.sendMessage(
          widget.peerId,
          text,
          replyToMessageId: replyTarget?.messageId,
        );
      }
      // 消息真实落库后会通过 WebSocket 回显替换乐观消息；离线时保留在本地发送队列。
      _scrollToBottom();
    } catch (e) {
      if (mounted) {
        setState(() {
          _messages = _messages
              .where((m) => m.messageId != optimistic.messageId)
              .toList();
          _messageController.text = text;
          _replyTarget = replyTarget;
        });
        AppToast.error(context, context.tr('发送失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _sendMedia() async {
    if (_sending || _uploading) return;
    final file = await openFile();
    if (file == null) return;
    const maxMediaBytes = 25 * 1024 * 1024;
    try {
      final bytes = await file.readAsBytes();
      if (bytes.isEmpty || bytes.length > maxMediaBytes) {
        if (mounted) {
          AppToast.error(context, context.tr('文件超过 25 MiB 限制'));
        }
        return;
      }
      final uploadId = BigInt.from(
        DateTime.now().microsecondsSinceEpoch * 1000,
      );
      if (mounted) {
        setState(() {
          _uploading = true;
          _uploadCancelling = false;
          _uploadId = uploadId;
          _uploadSent = 0;
          _uploadTotal = bytes.length;
        });
      }
      final repo = ref.read(chatRepositoryProvider);
      final queued = await repo.sendMediaMessageWithProgress(
        uploadId: uploadId,
        peerId: widget.peerId,
        isGroup: widget.isGroup,
        fileName: file.name,
        bytes: bytes,
      );
      if (queued && mounted) {
        AppToast.info(context, context.tr('已加入发送队列'));
      }
      final messages = await repo.openConversation(
        widget.peerId,
        widget.isGroup,
      );
      if (mounted) {
        setState(() => _messages = messages);
        _scrollToBottom();
      }
    } catch (e) {
      if (mounted && !_uploadCancelling) {
        final message = e.toString();
        if (!message.contains('upload cancelled')) {
          AppToast.error(context, context.tr('发送媒体失败'), detail: message);
        }
      }
    } finally {
      if (mounted) {
        setState(() {
          _uploading = false;
          _uploadCancelling = false;
          _uploadId = null;
          _uploadSent = 0;
          _uploadTotal = 0;
        });
      }
    }
  }

  Future<void> _cancelUpload() async {
    final id = _uploadId;
    if (id == null) return;
    setState(() => _uploadCancelling = true);
    await ref.read(chatRepositoryProvider).cancelMediaUpload(id);
  }

  void _appendOrUpdateMessage(ChatMessageDto msg) {
    if (!mounted) return;
    final index = _messages.indexWhere((m) => m.messageId == msg.messageId);
    if (index >= 0) {
      setState(() => _messages[index] = msg);
      return;
    }
    var replacedOptimistic = false;
    if (msg.senderId == _myUserId) {
      final threshold = BigInt.from(1) << 60;
      final optIndex = _messages.lastIndexWhere(
        (m) => m.messageId > threshold && m.message == msg.message,
      );
      if (optIndex >= 0) {
        setState(() => _messages[optIndex] = msg);
        replacedOptimistic = true;
      }
    }
    if (!replacedOptimistic) {
      setState(() => _messages = [..._messages, msg]);
    }
    _scrollToBottom();
  }

  List<int> _extractMentions(String text) {
    if (!widget.isGroup) return const [];
    final ids = <int>{};
    final entries = _memberNames.entries.toList()
      ..sort((a, b) => b.value.length.compareTo(a.value.length));
    bool isMentionBoundary(String ch) {
      final code = ch.codeUnitAt(0);
      final asciiWord =
          (code >= 48 && code <= 57) ||
          (code >= 65 && code <= 90) ||
          (code >= 97 && code <= 122) ||
          ch == '_';
      return !asciiWord;
    }

    for (final entry in entries) {
      if (entry.key == _myUserId || entry.value.isEmpty) continue;
      final token = '@${entry.value}';
      var start = 0;
      while (true) {
        final index = text.indexOf(token, start);
        if (index < 0) break;
        final end = index + token.length;
        if (end >= text.length || isMentionBoundary(text[end])) {
          ids.add(entry.key);
          break;
        }
        start = index + 1;
      }
    }
    return ids.toList();
  }

  String _senderName(int userId) {
    if (userId == _myUserId) return context.tr('我');
    return _memberNames[userId] ??
        (widget.isGroup ? '用户 $userId' : widget.peerName);
  }

  String _messagePreview(ChatMessageDto msg) {
    if (msg.messageType == 'image') return context.tr('收到图片');
    if (msg.messageType == 'video') return context.tr('视频');
    if (msg.messageType == 'audio') return context.tr('语音');
    if (msg.messageType == 'file') return context.tr('文件');
    return msg.message;
  }

  Future<void> _showMessageActions(
    ChatMessageDto msg, {
    required bool isMine,
  }) async {
    final recalled = msg.message == '消息已撤回';
    final canEdit = isMine && msg.messageType == 'text' && !recalled;
    final isPinned = _pinnedIds.contains(msg.messageId);
    final action = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      builder: (context) => SafeArea(
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (!recalled)
                ListTile(
                  leading: const Icon(Icons.reply),
                  title: Text(context.tr('回复')),
                  onTap: () => Navigator.pop(context, 'reply'),
                ),
              if (!recalled)
                ListTile(
                  leading: const Icon(Icons.add_reaction_outlined),
                  title: Text(context.tr('表情回应')),
                  onTap: () => Navigator.pop(context, 'react'),
                ),
              ListTile(
                leading: const Icon(Icons.bookmark_add_outlined),
                title: Text(context.tr('收藏')),
                onTap: () => Navigator.pop(context, 'favorite'),
              ),
              ListTile(
                leading: Icon(
                  isPinned ? Icons.push_pin : Icons.push_pin_outlined,
                ),
                title: Text(isPinned ? context.tr('取消置顶') : context.tr('置顶')),
                onTap: () => Navigator.pop(context, 'pin'),
              ),
              ListTile(
                leading: const Icon(Icons.checklist),
                title: Text(context.tr('多选')),
                onTap: () => Navigator.pop(context, 'select'),
              ),
              if (canEdit)
                ListTile(
                  leading: const Icon(Icons.edit),
                  title: Text(context.tr('编辑')),
                  onTap: () => Navigator.pop(context, 'edit'),
                ),
              if (isMine && !recalled)
                ListTile(
                  leading: const Icon(Icons.undo),
                  title: Text(context.tr('撤回')),
                  onTap: () => Navigator.pop(context, 'recall'),
                ),
            ],
          ),
        ),
      ),
    );
    if (!mounted) return;
    switch (action) {
      case 'reply':
        setState(() => _replyTarget = msg);
      case 'react':
        await _pickReaction(msg);
      case 'favorite':
        await _favoriteMessage(msg);
      case 'pin':
        await _togglePin(msg);
      case 'select':
        _enterSelection(msg);
      case 'edit':
        await _editMessage(msg);
      case 'recall':
        await _recallMessage(msg);
    }
  }

  String? _replyPreviewFor(ChatMessageDto msg) {
    final replyId = msg.replyToMessageId;
    if (replyId == null) return null;
    ChatMessageDto? target;
    for (final candidate in _messages) {
      if (candidate.messageId == replyId) {
        target = candidate;
        break;
      }
    }
    if (target == null) return '#$replyId';
    final preview = _messagePreview(target);
    final clipped = preview.length > 60
        ? '${preview.substring(0, 60)}…'
        : preview;
    return '${_senderName(target.senderId)}: $clipped';
  }

  Future<void> _editMessage(ChatMessageDto msg) async {
    final controller = TextEditingController(text: msg.message);
    final newText = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('编辑消息')),
        content: TextField(controller: controller, maxLines: null),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text.trim()),
            child: Text(context.tr('保存')),
          ),
        ],
      ),
    );
    if (newText == null || newText.isEmpty || newText == msg.message) return;
    try {
      await ref
          .read(chatRepositoryProvider)
          .editMessage(msg.messageId, widget.isGroup, newText);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('修改失败'), detail: e.toString());
      }
    }
  }

  Future<void> _recallMessage(ChatMessageDto msg) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('撤回')),
        content: Text(context.tr('确认撤回这条消息？')),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(context.tr('确定')),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await ref
          .read(chatRepositoryProvider)
          .recallMessage(msg.messageId, widget.isGroup);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  Future<void> _refreshAnnouncement() async {
    if (!widget.isGroup) return;
    try {
      final info = await ref
          .read(chatRepositoryProvider)
          .getGroupInfo(widget.peerId);
      if (mounted) {
        setState(() => _announcement = info.announcement);
      }
    } catch (_) {
      // 忽略刷新失败
    }
  }

  Future<void> _toggleReaction(ChatMessageDto msg, String emoji) async {
    final myId = _myUserId;
    if (myId == null) return;
    final current = _reactions[msg.messageId] ?? const <ReactionGroupItem>[];
    final already = current.any(
      (r) => r.emoji == emoji && r.userIds.contains(myId),
    );
    try {
      final updated = await ref
          .read(chatRepositoryProvider)
          .setMessageReaction(msg.messageId, widget.isGroup, emoji, !already);
      if (mounted) {
        setState(() => _reactions[msg.messageId] = updated);
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  Future<void> _pickReaction(ChatMessageDto msg) async {
    const emojis = ['👍', '❤️', '😂', '😮', '😢', '🎉'];
    final emoji = await showModalBottomSheet<String>(
      context: context,
      builder: (context) => SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Wrap(
            spacing: 12,
            runSpacing: 12,
            children: [
              for (final e in emojis)
                InkWell(
                  borderRadius: BorderRadius.circular(24),
                  onTap: () => Navigator.pop(context, e),
                  child: Container(
                    padding: const EdgeInsets.all(10),
                    decoration: BoxDecoration(
                      color: Theme.of(
                        context,
                      ).colorScheme.surfaceContainerHighest,
                      shape: BoxShape.circle,
                    ),
                    child: Text(e, style: const TextStyle(fontSize: 24)),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
    if (emoji != null) {
      await _toggleReaction(msg, emoji);
    }
  }

  Future<void> _favoriteMessage(ChatMessageDto msg) async {
    try {
      await ref
          .read(chatRepositoryProvider)
          .setMessageFavorite(msg.messageId, widget.isGroup, true);
      if (mounted) AppToast.success(context, context.tr('已收藏'));
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  Future<void> _refreshPinned() async {
    try {
      final pinned = await ref
          .read(chatRepositoryProvider)
          .listPinnedMessages(widget.peerId, widget.isGroup);
      if (mounted) {
        setState(() {
          _pinned = pinned;
          _pinnedIds
            ..clear()
            ..addAll(pinned.map((m) => m.messageId));
        });
      }
    } catch (_) {}
  }

  Future<void> _togglePin(ChatMessageDto msg) async {
    final pinned = !_pinnedIds.contains(msg.messageId);
    try {
      await ref
          .read(chatRepositoryProvider)
          .setMessagePin(msg.messageId, widget.isGroup, pinned);
      await _refreshPinned();
      if (mounted) {
        AppToast.success(
          context,
          pinned ? context.tr('已置顶') : context.tr('已取消置顶'),
        );
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  void _enterSelection(ChatMessageDto msg) {
    setState(() {
      _selecting = true;
      _selectedIds
        ..clear()
        ..add(msg.messageId);
    });
  }

  void _exitSelection() {
    setState(() {
      _selecting = false;
      _selectedIds.clear();
    });
  }

  void _toggleSelected(ChatMessageDto msg) {
    setState(() {
      if (_selectedIds.contains(msg.messageId)) {
        _selectedIds.remove(msg.messageId);
      } else {
        _selectedIds.add(msg.messageId);
      }
    });
  }

  Future<void> _openForwardDialog() async {
    if (_selectedIds.isEmpty) return;
    ContactListDto contacts;
    try {
      contacts = await ref.read(chatRepositoryProvider).getContactsLocal();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载好友列表失败'), detail: e.toString());
      }
      return;
    }
    if (!mounted) return;
    final selectedTargets = <String>{};
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => StatefulBuilder(
        builder: (context, setDialogState) => AlertDialog(
          title: Text(context.tr('选择转发目标')),
          content: SizedBox(
            width: 360,
            height: 400,
            child: ListView(
              children: [
                for (final friend in contacts.friends)
                  CheckboxListTile(
                    dense: true,
                    value: selectedTargets.contains('0:${friend.userId}'),
                    title: Text(friend.username),
                    subtitle: Text('ID: ${friend.userId}'),
                    onChanged: (checked) => setDialogState(() {
                      final key = '0:${friend.userId}';
                      if (checked == true) {
                        selectedTargets.add(key);
                      } else {
                        selectedTargets.remove(key);
                      }
                    }),
                  ),
                for (final group in contacts.groups)
                  CheckboxListTile(
                    dense: true,
                    value: selectedTargets.contains('1:${group.groupId}'),
                    title: Text(group.title),
                    subtitle: Text('ID: ${group.groupId}'),
                    onChanged: (checked) => setDialogState(() {
                      final key = '1:${group.groupId}';
                      if (checked == true) {
                        selectedTargets.add(key);
                      } else {
                        selectedTargets.remove(key);
                      }
                    }),
                  ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context, false),
              child: Text(context.tr('取消')),
            ),
            FilledButton(
              onPressed: () {
                if (selectedTargets.isEmpty) {
                  AppToast.error(context, context.tr('请选择至少一个目标'));
                  return;
                }
                Navigator.pop(context, true);
              },
              child: Text(context.tr('确认转发')),
            ),
          ],
        ),
      ),
    );
    if (confirmed != true) return;
    final targets = [
      for (final key in selectedTargets)
        if (key.startsWith('1:'))
          (peerId: int.parse(key.substring(2)), isGroup: true)
        else
          (peerId: int.parse(key.substring(2)), isGroup: false),
    ];
    final messages = [
      for (final id in _selectedIds) (messageId: id, isGroup: widget.isGroup),
    ];
    try {
      await ref
          .read(chatRepositoryProvider)
          .forwardMessages(messages: messages, targets: targets);
      if (mounted) {
        _exitSelection();
        AppToast.success(context, context.tr('已转发'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  Future<void> _exportMessages() async {
    try {
      final list = await ref
          .read(chatRepositoryProvider)
          .exportConversationMessages(
            peerId: widget.peerId,
            isGroup: widget.isGroup,
            limit: 200,
          );
      if (!mounted) return;
      final lines = [
        for (final m in list.reversed)
          '#${m.messageId} ${m.senderId} ${
              DateTime.fromMillisecondsSinceEpoch(
                m.timestamp.toInt(),
              ).toIso8601String()
            } [${m.messageType}] ${m.message}',
      ];
      final text = lines.join('\n');
      await showDialog<void>(
        context: context,
        builder: (context) => AlertDialog(
          title: Text(context.tr('消息导出')),
          content: SizedBox(
            width: 520,
            height: 360,
            child: SingleChildScrollView(
              child: SelectableText(lines.isEmpty ? '无消息' : text),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () async {
                await Clipboard.setData(ClipboardData(text: text));
                if (context.mounted) {
                  AppToast.success(context, context.tr('已复制到剪贴板'));
                }
              },
              child: Text(context.tr('复制')),
            ),
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: Text(context.tr('关闭')),
            ),
          ],
        ),
      );
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('导出失败'), detail: e.toString());
      }
    }
  }

  Future<void> _openServerSearch() async {
    await Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => ServerSearchScreen(
          peerId: widget.peerId,
          isGroup: widget.isGroup,
          peerName: widget.peerName,
          memberNames: _memberNames,
        ),
      ),
    );
  }

  Future<void> _showMuteDialog() async {
    final choice = await showModalBottomSheet<String>(
      context: context,
      builder: (context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (_muted)
              ListTile(
                leading: const Icon(Icons.notifications_active),
                title: Text(context.tr('取消免打扰')),
                onTap: () => Navigator.pop(context, 'off'),
              ),
            for (final entry in const [
              ('1h', '1小时', 3600),
              ('8h', '8小时', 28800),
              ('24h', '24小时', 86400),
            ])
              ListTile(
                leading: const Icon(Icons.notifications_off_outlined),
                title: Text(context.tr(entry.$2)),
                onTap: () => Navigator.pop(context, entry.$1),
              ),
            ListTile(
              leading: const Icon(Icons.do_not_disturb_on),
              title: Text(context.tr('永久')),
              onTap: () => Navigator.pop(context, 'forever'),
            ),
          ],
        ),
      ),
    );
    if (choice == null) return;
    var muted = true;
    int? mutedUntil;
    final now = DateTime.now().millisecondsSinceEpoch;
    switch (choice) {
      case 'off':
        muted = false;
      case '1h':
        mutedUntil = now + 3600 * 1000;
      case '8h':
        mutedUntil = now + 28800 * 1000;
      case '24h':
        mutedUntil = now + 86400 * 1000;
      case 'forever':
        mutedUntil = null;
    }
    try {
      final info = await ref
          .read(chatRepositoryProvider)
          .setConversationMute(
            peerId: widget.peerId,
            isGroup: widget.isGroup,
            muted: muted,
            mutedUntil: mutedUntil,
          );
      if (mounted) {
        setState(() => _muted = info.muted);
        AppToast.success(context, context.tr('设置已保存'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  Future<void> _showPinnedDialog() async {
    await showDialog<void>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('置顶消息')),
        content: SizedBox(
          width: 400,
          height: 360,
          child: _pinned.isEmpty
              ? Center(child: Text(context.tr('暂无置顶消息')))
              : ListView.builder(
                  itemCount: _pinned.length,
                  itemBuilder: (context, index) {
                    final msg = _pinned[index];
                    return ListTile(
                      title: Text(
                        _messagePreview(msg),
                        maxLines: 3,
                        overflow: TextOverflow.ellipsis,
                      ),
                      subtitle: Text(_senderName(msg.senderId)),
                      trailing: IconButton(
                        tooltip: context.tr('取消置顶'),
                        icon: const Icon(Icons.push_pin_outlined),
                        onPressed: () async {
                          try {
                            await ref
                                .read(chatRepositoryProvider)
                                .setMessagePin(
                                  msg.messageId,
                                  widget.isGroup,
                                  false,
                                );
                            await _refreshPinned();
                            if (context.mounted) Navigator.pop(context);
                          } catch (e) {
                            if (context.mounted) {
                              AppToast.error(
                                context,
                                context.tr('操作失败'),
                                detail: e.toString(),
                              );
                            }
                          }
                        },
                      ),
                    );
                  },
                ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('关闭')),
          ),
        ],
      ),
    );
  }

  void _scrollToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_scrollController.hasClients) {
        _scrollController.animateTo(
          _scrollController.position.maxScrollExtent,
          duration: const Duration(milliseconds: 200),
          curve: Curves.easeOut,
        );
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(eventStreamProvider, (prev, next) {
      next.whenData((event) {
        if (event.kind == 'message_failed') {
          final raw = event.messageJson ?? '';
          final message = raw.contains('|')
              ? raw.split('|').skip(1).join('|')
              : raw;
          AppToast.error(context, context.tr('发送失败'), detail: message);
          return;
        }
        if (event.kind == 'contacts_updated') {
          if (widget.isGroup) {
            _refreshAnnouncement();
          }
          return;
        }
        if (event.kind == 'message_reactions_updated') {
          final raw = event.messageJson;
          if (raw == null) return;
          try {
            final update = ConversationReactionItem.fromJson(
              jsonDecode(raw) as Map<String, dynamic>,
            );
            if (update.isGroup != widget.isGroup) return;
            if (mounted) {
              setState(() {
                if (update.reactions.isEmpty) {
                  _reactions.remove(update.messageId);
                } else {
                  _reactions[update.messageId] = update.reactions;
                }
              });
            }
          } catch (_) {}
          return;
        }
        if (event.peerId != widget.peerId || event.isGroup != widget.isGroup) {
          return;
        }
        if (event.kind == 'media_upload_progress') {
          final raw = event.messageJson;
          if (raw == null) return;
          try {
            final data = jsonDecode(raw) as Map<String, dynamic>;
            final uploadId = BigInt.from(data['upload_id'] ?? 0);
            if (uploadId != _uploadId) return;
            if (mounted) {
              setState(() {
                _uploadSent = (data['sent'] as num?)?.toInt() ?? 0;
                _uploadTotal = (data['total'] as num?)?.toInt() ?? 0;
              });
            }
          } catch (_) {}
          return;
        }
        if (event.kind == 'new_message' || event.kind == 'message_updated') {
          final msg = ref.read(chatRepositoryProvider).parseEventMessage(event);
          if (msg == null) return;
          _appendOrUpdateMessage(msg);
          final myId = _myUserId;
          if (event.kind == 'new_message' &&
              myId != null &&
              msg.senderId != myId &&
              msg.mentions.contains(myId)) {
            AppToast.info(
              context,
              context.tr('有人@你'),
              detail: _messagePreview(msg),
            );
          }
        } else if (event.kind == 'typing') {
          final raw = event.messageJson;
          if (raw == null) return;
          try {
            final data = jsonDecode(raw) as Map<String, dynamic>;
            final userId = (data['user_id'] as num?)?.toInt() ?? 0;
            if (userId == 0 || userId == _myUserId) return;
            setState(() => _typingUsers.add(userId));
            _typingTimers[userId]?.cancel();
            _typingTimers[userId] = Timer(const Duration(seconds: 3), () {
              if (mounted) {
                setState(() => _typingUsers.remove(userId));
              }
            });
          } catch (_) {}
        } else if (event.kind == 'message_failed') {
          final raw = event.messageJson ?? '';
          final message = raw.contains('|')
              ? raw.split('|').skip(1).join('|')
              : raw;
          AppToast.error(context, context.tr('发送失败'), detail: message);
        }
      });
    });

    return Scaffold(
      appBar: _selecting
          ? AppBar(
              leading: IconButton(
                icon: const Icon(Icons.close),
                onPressed: _exitSelection,
              ),
              title: Text('${context.tr('已选择')} ${_selectedIds.length}'),
              actions: [
                IconButton(
                  tooltip: context.tr('转发'),
                  onPressed: _selectedIds.isEmpty ? null : _openForwardDialog,
                  icon: const Icon(Icons.forward),
                ),
              ],
            )
          : AppBar(
              title: Row(
                children: [
                  AvatarWidget(
                    localPath: widget.avatarPath,
                    label: widget.peerName,
                    radius: 18,
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(widget.peerName),
                        Text(
                          widget.isGroup
                              ? (context.tr('群聊') +
                                    (_muteAll
                                        ? ' · ${context.tr('全员禁言')}'
                                        : ''))
                              : context.tr('私聊'),
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
              actions: [
                IconButton(
                  tooltip: context.tr('搜索当前会话'),
                  icon: const Icon(Icons.search),
                  onPressed: _openServerSearch,
                ),
                IconButton(
                  tooltip: context.tr('导出消息'),
                  icon: const Icon(Icons.file_download_outlined),
                  onPressed: _exportMessages,
                ),
                IconButton(
                  tooltip: context.tr('消息免打扰'),
                  icon: Icon(
                    _muted ? Icons.notifications_off : Icons.notifications_none,
                  ),
                  onPressed: _showMuteDialog,
                ),
              ],
            ),
      body: Column(
        children: [
          if (widget.isGroup &&
              _announcement != null &&
              _announcement!.trim().isNotEmpty)
            Container(
              width: double.infinity,
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              color: Theme.of(context).colorScheme.secondaryContainer,
              child: Row(
                children: [
                  const Icon(Icons.campaign_outlined, size: 18),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      '${context.tr('群公告')}: ${_announcement!.trim()}',
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ),
                ],
              ),
            ),
          if (_pinned.isNotEmpty)
            Material(
              color: Theme.of(context).colorScheme.tertiaryContainer,
              child: InkWell(
                onTap: _showPinnedDialog,
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 8,
                  ),
                  child: Row(
                    children: [
                      const Icon(Icons.push_pin, size: 16),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          '${context.tr('置顶消息')} (${_pinned.length}): '
                          '${_messagePreview(_pinned.first)}',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          if (_loadingMore) const LinearProgressIndicator(minHeight: 2),
          Expanded(
            child: _loading
                ? const Center(child: CircularProgressIndicator())
                : _error != null
                ? Center(child: Text(_error!))
                : _messages.isEmpty
                ? Center(child: Text(context.tr('暂无消息')))
                : ListView.builder(
                    controller: _scrollController,
                    padding: const EdgeInsets.all(16),
                    itemCount: _messages.length,
                    itemBuilder: (context, index) {
                      final msg = _messages[index];
                      final isMine = msg.senderId == _myUserId;
                      final bubble = MessageBubble(
                        message: msg,
                        isMine: isMine,
                        avatarPath: isMine ? null : widget.avatarPath,
                        senderName: widget.isGroup && !isMine
                            ? (_memberNames[msg.senderId] ??
                                  '用户 ${msg.senderId}')
                            : null,
                        replyPreview: _replyPreviewFor(msg),
                        mentionedMe:
                            _myUserId != null &&
                            msg.mentions.contains(_myUserId),
                        reactions:
                            _reactions[msg.messageId] ??
                            const <ReactionGroupItem>[],
                        onReactionTap: (emoji) {
                          if (!_selecting) _toggleReaction(msg, emoji);
                        },
                      );
                      final item = GestureDetector(
                        onLongPress: () => _selecting
                            ? _toggleSelected(msg)
                            : _showMessageActions(msg, isMine: isMine),
                        onTap: _selecting ? () => _toggleSelected(msg) : null,
                        child: bubble,
                      );
                      if (!_selecting) return item;
                      return Row(
                        children: [
                          Checkbox(
                            value: _selectedIds.contains(msg.messageId),
                            onChanged: (_) => _toggleSelected(msg),
                          ),
                          Expanded(child: item),
                        ],
                      );
                    },
                  ),
          ),
          if (_typingUsers.isNotEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
              child: Align(
                alignment: Alignment.centerLeft,
                child: Text(
                  '${_typingUsers.map((id) => widget.isGroup ? (_memberNames[id] ?? 'ID $id') : widget.peerName).join(', ')} ${context.tr('正在输入…')}',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
            ),
          _buildInputBar(),
        ],
      ),
    );
  }

  Widget _buildInputBar() {
    return Container(
      padding: const EdgeInsets.all(8),
      decoration: BoxDecoration(
        color: Theme.of(context).colorScheme.surfaceContainerHighest,
        border: Border(
          top: BorderSide(color: Theme.of(context).colorScheme.outlineVariant),
        ),
      ),
      child: SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (_uploading && _uploadId != null)
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 4,
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: LinearProgressIndicator(
                        minHeight: 4,
                        value: _uploadTotal > 0
                            ? (_uploadSent / _uploadTotal).clamp(0.0, 1.0)
                            : null,
                      ),
                    ),
                    const SizedBox(width: 8),
                    Text(
                      _uploadTotal > 0
                          ? '${(_uploadSent * 100 / _uploadTotal).round()}%'
                          : context.tr('上传中...'),
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                    IconButton(
                      visualDensity: VisualDensity.compact,
                      tooltip: context.tr('取消上传'),
                      onPressed: _uploadCancelling ? null : _cancelUpload,
                      icon: const Icon(Icons.cancel_outlined, size: 18),
                    ),
                  ],
                ),
              ),
            if (_replyTarget != null)
              Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 4,
                ),
                child: Row(
                  children: [
                    const Icon(Icons.reply, size: 16),
                    const SizedBox(width: 6),
                    Expanded(
                      child: Text(
                        '${context.tr('回复')} ${_senderName(_replyTarget!.senderId)}: '
                        '${_messagePreview(_replyTarget!)}',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    ),
                    IconButton(
                      visualDensity: VisualDensity.compact,
                      tooltip: context.tr('取消'),
                      icon: const Icon(Icons.close, size: 18),
                      onPressed: () => setState(() => _replyTarget = null),
                    ),
                  ],
                ),
              ),
            Row(
              children: [
                IconButton(
                  tooltip: context.tr('发送文件/图片'),
                  onPressed: _sending ? null : _sendMedia,
                  icon: const Icon(Icons.attach_file),
                ),
                Expanded(
                  child: TextField(
                    controller: _messageController,
                    decoration: InputDecoration(
                      hintText: context.tr('输入消息...'),
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(24),
                      ),
                      contentPadding: const EdgeInsets.symmetric(
                        horizontal: 16,
                        vertical: 8,
                      ),
                    ),
                    maxLines: null,
                    textInputAction: TextInputAction.send,
                    onChanged: (_) => _notifyTyping(),
                    onSubmitted: (_) => _sendMessage(),
                  ),
                ),
                const SizedBox(width: 8),
                IconButton.filled(
                  onPressed: _sending ? null : _sendMessage,
                  icon: _sending
                      ? const SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Icon(Icons.send),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  @override
  void dispose() {
    final container = _container;
    if (container != null) {
      final active = container.read(activeChatProvider);
      if (active?.peerId == widget.peerId &&
          active?.isGroup == widget.isGroup) {
        container.read(activeChatProvider.notifier).state = null;
      }
    }
    for (final timer in _typingTimers.values) {
      timer.cancel();
    }
    _messageController.dispose();
    _scrollController.dispose();
    super.dispose();
  }
}
