import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import '../widgets/message_bubble.dart';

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
  String? _error;
  DateTime? _lastTypingSent;
  final Map<int, Timer> _typingTimers = {};
  final Set<int> _typingUsers = {};

  @override
  void initState() {
    super.initState();
    _scrollController.addListener(_onScroll);
    ref.read(activeChatProvider.notifier).state =
        (peerId: widget.peerId, isGroup: widget.isGroup);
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
      final messages = await repo.openConversation(widget.peerId, widget.isGroup);
      final names = <int, String>{};
      if (widget.isGroup) {
        try {
          final members = await repo.getGroupMembersDetail(widget.peerId);
          for (final member in members) {
            names[member.userId] = member.username;
          }
        } catch (_) {
          // 成员名获取失败时退回显示用户 ID。
        }
      }
      if (mounted) {
        setState(() {
          _myUserId = state.userId;
          _messages = messages;
          _memberNames = names;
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
      final older = await ref.read(chatRepositoryProvider).queryLocalMessages(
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
    if (text.isEmpty || _myUserId == null || _sending) return;

    _messageController.clear();

    final optimistic = ChatMessageDto(
      messageId: BigInt.from(
        DateTime.now().microsecondsSinceEpoch * 1000,
      ),
      senderId: _myUserId!,
      message: text,
      timestamp: DateTime.now().millisecondsSinceEpoch,
      messageType: 'text',
    );

    setState(() {
      _sending = true;
      _messages = [..._messages, optimistic];
    });
    _scrollToBottom();

    try {
      final repo = ref.read(chatRepositoryProvider);
      if (widget.isGroup) {
        await repo.sendGroupMessage(widget.peerId, text);
      } else {
        await repo.sendMessage(widget.peerId, text);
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
        });
        AppToast.error(context, context.tr('发送失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _sendMedia() async {
    final controller = TextEditingController();
    final path = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('发送文件/图片')),
        content: TextField(
          controller: controller,
          decoration: InputDecoration(
            labelText: context.tr('本地文件路径'),
            hintText: '/path/to/file.png',
            border: OutlineInputBorder(),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text.trim()),
            child: Text(context.tr('发送')),
          ),
        ],
      ),
    );
    if (path == null || path.isEmpty || _sending) return;
    try {
      final file = File(path);
      final bytes = await file.readAsBytes();
      final name = path.split(Platform.pathSeparator).last;
      setState(() => _sending = true);
      final repo = ref.read(chatRepositoryProvider);
      await repo.sendMediaMessage(
        peerId: widget.peerId,
        isGroup: widget.isGroup,
        fileName: name,
        bytes: bytes,
      );
      final messages = await repo.openConversation(widget.peerId, widget.isGroup);
      if (mounted) {
        setState(() => _messages = messages);
        _scrollToBottom();
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('发送媒体失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _sending = false);
    }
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

  Future<void> _showMessageActions(ChatMessageDto msg) async {
    final canEdit = msg.messageType == 'text' && msg.message != '消息已撤回';
    final action = await showModalBottomSheet<String>(
      context: context,
      builder: (context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (canEdit)
              ListTile(
                leading: const Icon(Icons.edit),
                title: Text(context.tr('编辑')),
                onTap: () => Navigator.pop(context, 'edit'),
              ),
            ListTile(
              leading: const Icon(Icons.undo),
              title: Text(context.tr('撤回')),
              onTap: () => Navigator.pop(context, 'recall'),
            ),
          ],
        ),
      ),
    );
    if (action == 'edit') {
      await _editMessage(msg);
    } else if (action == 'recall') {
      await _recallMessage(msg);
    }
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
          final message = raw.contains('|') ? raw.split('|').skip(1).join('|') : raw;
          AppToast.error(context, context.tr('发送失败'), detail: message);
          return;
        }
        if (event.peerId != widget.peerId || event.isGroup != widget.isGroup) {
          return;
        }
        if (event.kind == 'new_message' || event.kind == 'message_updated') {
          final msg = ref.read(chatRepositoryProvider).parseEventMessage(event);
          if (msg == null) return;
          _appendOrUpdateMessage(msg);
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
          final message = raw.contains('|') ? raw.split('|').skip(1).join('|') : raw;
          AppToast.error(
            context,
            context.tr('发送失败'),
            detail: message,
          );
        }
      });
    });

    return Scaffold(
      appBar: AppBar(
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
                    widget.isGroup ? context.tr('群聊') : context.tr('私聊'),
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
      body: Column(
        children: [
          if (_loadingMore)
            const LinearProgressIndicator(minHeight: 2),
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
                              );
                              if (!isMine) return bubble;
                              return GestureDetector(
                                onLongPress: () => _showMessageActions(msg),
                                child: bubble,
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
        child: Row(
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
      ),
    );
  }

  @override
  void dispose() {
    final active = ref.read(activeChatProvider);
    if (active?.peerId == widget.peerId && active?.isGroup == widget.isGroup) {
      ref.read(activeChatProvider.notifier).state = null;
    }
    for (final timer in _typingTimers.values) {
      timer.cancel();
    }
    _messageController.dispose();
    _scrollController.dispose();
    super.dispose();
  }
}
