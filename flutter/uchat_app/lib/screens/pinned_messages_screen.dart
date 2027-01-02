import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/app_toast.dart';

class PinnedMessagesScreen extends ConsumerStatefulWidget {
  final int peerId;
  final bool isGroup;
  final String peerName;
  final Map<int, String> memberNames;
  final int? myUserId;

  const PinnedMessagesScreen({
    super.key,
    required this.peerId,
    required this.isGroup,
    required this.peerName,
    this.memberNames = const {},
    this.myUserId,
  });

  @override
  ConsumerState<PinnedMessagesScreen> createState() =>
      _PinnedMessagesScreenState();
}

class _PinnedMessagesScreenState extends ConsumerState<PinnedMessagesScreen> {
  List<ChatMessageDto> _pinned = [];
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() => _loading = true);
    try {
      final pinned = await ref
          .read(chatRepositoryProvider)
          .listPinnedMessages(widget.peerId, widget.isGroup);
      if (mounted) setState(() => _pinned = pinned);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _unpin(ChatMessageDto msg) async {
    try {
      await ref
          .read(chatRepositoryProvider)
          .setMessagePin(msg.messageId, widget.isGroup, false);
      if (mounted) {
        setState(
          () => _pinned.removeWhere((m) => m.messageId == msg.messageId),
        );
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  String _preview(ChatMessageDto msg) {
    if (msg.messageType == 'image') return context.tr('收到图片');
    if (msg.messageType == 'video') return context.tr('视频');
    if (msg.messageType == 'audio') return context.tr('语音');
    if (msg.messageType == 'file') return context.tr('文件');
    return msg.message;
  }

  String _sender(ChatMessageDto msg) {
    if (msg.senderId == widget.myUserId) return context.tr('我');
    return widget.memberNames[msg.senderId] ??
        (widget.isGroup ? '用户 ${msg.senderId}' : widget.peerName);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('置顶消息'))),
      body: _loading && _pinned.isEmpty
          ? const Center(child: CircularProgressIndicator())
          : RefreshIndicator(
              onRefresh: _load,
              child: _pinned.isEmpty
                  ? ListView(
                      physics: const AlwaysScrollableScrollPhysics(),
                      padding: const EdgeInsets.symmetric(vertical: 100),
                      children: [Center(child: Text(context.tr('暂无置顶消息')))],
                    )
                  : ListView.separated(
                      physics: const AlwaysScrollableScrollPhysics(),
                      itemCount: _pinned.length,
                      separatorBuilder: (_, _) => const Divider(height: 1),
                      itemBuilder: (context, index) {
                        final msg = _pinned[index];
                        return ListTile(
                          title: Text(
                            _preview(msg),
                            maxLines: 3,
                            overflow: TextOverflow.ellipsis,
                          ),
                          subtitle: Text(
                            '${_sender(msg)} · ${widget.peerName}',
                          ),
                          trailing: IconButton(
                            tooltip: context.tr('取消置顶'),
                            icon: const Icon(Icons.push_pin_outlined),
                            onPressed: () => _unpin(msg),
                          ),
                        );
                      },
                    ),
            ),
    );
  }
}
