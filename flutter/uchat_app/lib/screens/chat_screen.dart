import 'package:flutter/material.dart';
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
  int? _myUserId;
  bool _loading = true;
  bool _loadingMore = false;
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
      if (mounted) {
        setState(() {
          _myUserId = state.userId;
          _messages = messages;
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
        AppToast.error(context, '加载历史消息失败', detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loadingMore = false);
    }
  }

  Future<void> _sendMessage() async {
    final text = _messageController.text.trim();
    if (text.isEmpty || _myUserId == null) return;

    _messageController.clear();

    final optimistic = ChatMessageDto(
      messageId: BigInt.from(DateTime.now().millisecondsSinceEpoch),
      senderId: _myUserId!,
      message: text,
      timestamp: DateTime.now().millisecondsSinceEpoch,
      messageType: 'text',
    );

    setState(() => _messages = [..._messages, optimistic]);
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
        AppToast.error(context, '发送失败', detail: e.toString());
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
                    widget.isGroup ? '群聊' : '私聊',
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
                        ? const Center(child: Text('暂无消息'))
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
                                    ? '用户 ${msg.senderId}'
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
            Expanded(
              child: TextField(
                controller: _messageController,
                decoration: InputDecoration(
                  hintText: '输入消息...',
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
              onPressed: _sendMessage,
              icon: const Icon(Icons.send),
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
