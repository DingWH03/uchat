import 'dart:io';

import 'package:flutter/material.dart';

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

  @override
  void initState() {
    super.initState();
    _scrollController.addListener(_onScroll);
    _loadInitial();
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
      final messages = await repo.openConversation(widget.peerId, widget.isGroup);
      if (mounted) {
        setState(() => _messages = messages);
        _scrollToBottom();
      }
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
        if (event.kind != 'new_message') return;
        if (event.peerId != widget.peerId || event.isGroup != widget.isGroup) {
          return;
        }
        final msg = ref.read(chatRepositoryProvider).parseEventMessage(event);
        if (msg == null || !mounted) return;
        final exists = _messages.any((m) => m.messageId == msg.messageId);
        if (!exists) {
          setState(() => _messages = [..._messages, msg]);
          _scrollToBottom();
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
                              return MessageBubble(
                                message: msg,
                                isMine: isMine,
                                avatarPath: isMine ? null : widget.avatarPath,
                                senderName: widget.isGroup && !isMine
                                    ? (_memberNames[msg.senderId] ??
                                        '用户 ${msg.senderId}')
                                    : null,
                              );
                            },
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
    _messageController.dispose();
    _scrollController.dispose();
    super.dispose();
  }
}
