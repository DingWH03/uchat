import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';

class AddFriendScreen extends ConsumerStatefulWidget {
  final String? initialUserId;

  const AddFriendScreen({super.key, this.initialUserId});

  @override
  ConsumerState<AddFriendScreen> createState() => _AddFriendScreenState();
}

class _AddFriendScreenState extends ConsumerState<AddFriendScreen> {
  late final TextEditingController _controller;
  UserDetailItem? _preview;
  bool _loading = false;
  bool _sending = false;
  bool _sent = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: widget.initialUserId ?? '');
    if ((widget.initialUserId ?? '').isNotEmpty) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _lookup());
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _lookup() async {
    final text = _controller.text.trim();
    final id = int.tryParse(text);
    if (id == null || id <= 0) {
      AppToast.error(context, context.tr('请输入有效的用户 ID'));
      return;
    }
    FocusScope.of(context).unfocus();
    setState(() {
      _loading = true;
      _error = null;
      _preview = null;
      _sent = false;
    });
    try {
      final info = await ref.read(chatRepositoryProvider).getFriendInfo(id);
      if (mounted) setState(() => _preview = info);
    } catch (e) {
      if (mounted) {
        setState(() => _error = e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _sendRequest(UserDetailItem user) async {
    setState(() => _sending = true);
    try {
      await ref.read(chatRepositoryProvider).addFriend(user.userId);
      ref.invalidate(contactsProvider);
      ref.invalidate(friendRequestsProvider);
      if (mounted) {
        setState(() => _sent = true);
        AppToast.success(context, context.tr('好友申请已发送'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('添加失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _copyMyId(int? userId) async {
    if (userId == null) return;
    await Clipboard.setData(ClipboardData(text: '$userId'));
    if (mounted) AppToast.success(context, context.tr('已复制'));
  }

  @override
  Widget build(BuildContext context) {
    final state = ref.watch(clientStateProvider).asData?.value;
    final contacts = ref.watch(contactsProvider).asData?.value;
    final overview = ref.watch(friendRequestsProvider).asData?.value;
    final myId = state?.userId;
    final preview = _preview;
    final isSelf = preview != null && preview.userId == myId;
    final isFriend =
        preview != null &&
        (contacts?.friends.any((f) => f.userId == preview.userId) ?? false);
    final hasIncoming =
        preview != null &&
        (overview?.incoming.any((r) => r.userId == preview.userId) ?? false);
    final hasOutgoing =
        preview != null &&
        (overview?.outgoing.any((r) => r.userId == preview.userId) ?? false);

    String? disabledReason;
    if (isSelf) {
      disabledReason = context.tr('不能添加自己为好友');
    } else if (isFriend) {
      disabledReason = context.tr('已是好友');
    } else if (hasIncoming) {
      disabledReason = context.tr('对方已向你发送申请，请在新的朋友中处理');
    } else if (_sent || hasOutgoing) {
      disabledReason = context.tr('等待验证');
    }

    return Scaffold(
      appBar: AppBar(title: Text(context.tr('添加好友'))),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Card(
            child: ListTile(
              leading: const Icon(Icons.badge_outlined),
              title: Text(context.tr('我的用户 ID')),
              subtitle: Text(myId == null ? context.tr('加载中…') : 'ID: $myId'),
              trailing: IconButton(
                tooltip: context.tr('复制用户 ID'),
                icon: const Icon(Icons.copy),
                onPressed: () => _copyMyId(myId),
              ),
            ),
          ),
          const SizedBox(height: 16),
          TextField(
            controller: _controller,
            keyboardType: TextInputType.number,
            textInputAction: TextInputAction.search,
            onSubmitted: (_) => _lookup(),
            decoration: InputDecoration(
              labelText: context.tr('用户 ID'),
              hintText: context.tr('输入用户 ID 查找'),
              prefixIcon: const Icon(Icons.person_search_outlined),
              suffixIcon: IconButton(
                tooltip: context.tr('查找'),
                onPressed: _loading ? null : _lookup,
                icon: const Icon(Icons.search),
              ),
            ),
          ),
          const SizedBox(height: 16),
          if (_loading) const LinearProgressIndicator(minHeight: 2),
          if (_error != null)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Text(
                  _error!,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
            ),
          if (preview != null) ...[
            const SizedBox(height: 8),
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  children: [
                    Row(
                      children: [
                        AvatarWidget(label: preview.username, radius: 28),
                        const SizedBox(width: 16),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                preview.username,
                                style: Theme.of(context).textTheme.titleMedium,
                              ),
                              const SizedBox(height: 4),
                              Text('ID: ${preview.userId}'),
                              Text(
                                '${context.tr('角色')}: ${preview.role}',
                                style: Theme.of(context).textTheme.bodySmall,
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 16),
                    SizedBox(
                      width: double.infinity,
                      child: FilledButton.icon(
                        onPressed: (_sending || disabledReason != null)
                            ? null
                            : () => _sendRequest(preview),
                        icon: _sending
                            ? const SizedBox(
                                width: 16,
                                height: 16,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                ),
                              )
                            : const Icon(Icons.person_add_alt_1),
                        label: Text(context.tr(disabledReason ?? '发送好友申请')),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
          const SizedBox(height: 24),
          Card(
            color: Theme.of(context).colorScheme.surfaceContainerHighest,
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Icon(Icons.tips_and_updates_outlined, size: 20),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Text(
                      context.tr('通过用户 ID 查找并发送好友申请'),
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
