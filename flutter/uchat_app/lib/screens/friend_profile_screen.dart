import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'chat_screen.dart';

class FriendProfileScreen extends ConsumerStatefulWidget {
  final int userId;
  final String initialUsername;
  final String? avatarPath;
  final bool assumeFriend;

  const FriendProfileScreen({
    super.key,
    required this.userId,
    required this.initialUsername,
    this.avatarPath,
    this.assumeFriend = true,
  });

  @override
  ConsumerState<FriendProfileScreen> createState() =>
      _FriendProfileScreenState();
}

class _FriendProfileScreenState extends ConsumerState<FriendProfileScreen> {
  UserDetailItem? _info;
  String? _localAvatar;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final repo = ref.read(chatRepositoryProvider);
      final info = await repo.getFriendInfo(widget.userId);
      final avatar = await repo.getLocalAvatarPath(widget.userId);
      if (mounted) {
        setState(() {
          _info = info;
          _localAvatar = avatar;
        });
      }
    } catch (_) {
      // 资料加载失败时仍展示传入的用户名与 ID。
    }
  }

  Future<void> _removeFriend() async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('删除好友')),
        content: Text(
          '${context.tr('确认删除好友')} ${_info?.username ?? widget.initialUsername}？',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(context.tr('删除')),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await ref.read(chatRepositoryProvider).removeFriend(widget.userId);
      ref.invalidate(contactsProvider);
      if (mounted) {
        AppToast.success(context, context.tr('删除成功'));
        Navigator.pop(context);
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('删除失败'), detail: e.toString());
      }
    }
  }

  Future<void> _addFriend() async {
    try {
      await ref.read(chatRepositoryProvider).addFriend(widget.userId);
      ref.invalidate(friendRequestsProvider);
      ref.invalidate(contactsProvider);
      if (mounted) {
        AppToast.success(context, context.tr('好友申请已发送'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('添加失败'), detail: e.toString());
      }
    }
  }

  void _openChat() {
    Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => ChatScreen(
          peerId: widget.userId,
          peerName: _info?.username ?? widget.initialUsername,
          isGroup: false,
          avatarPath: _localAvatar ?? widget.avatarPath,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final contacts = ref.watch(contactsProvider).asData?.value;
    final isFriend =
        contacts?.friends.any((f) => f.userId == widget.userId) ??
        widget.assumeFriend;
    final username = _info?.username ?? widget.initialUsername;
    final role = _info?.role;
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('用户资料'))),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          const SizedBox(height: 16),
          Center(
            child: AvatarWidget(
              localPath: _localAvatar ?? widget.avatarPath,
              label: username,
              radius: 48,
            ),
          ),
          const SizedBox(height: 16),
          Center(
            child: Text(
              username,
              style: Theme.of(context).textTheme.headlineSmall,
            ),
          ),
          const SizedBox(height: 4),
          Center(child: Text('ID: ${widget.userId}')),
          if (role != null) ...[
            const SizedBox(height: 4),
            Center(
              child: Text(
                '${context.tr('角色')}: $role',
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ),
          ],
          const SizedBox(height: 32),
          FilledButton.icon(
            onPressed: _openChat,
            icon: const Icon(Icons.chat_bubble_outline),
            label: Text(context.tr('发消息')),
          ),
          const SizedBox(height: 12),
          if (isFriend)
            OutlinedButton.icon(
              onPressed: _removeFriend,
              icon: const Icon(Icons.person_remove_outlined),
              label: Text(context.tr('删除好友')),
              style: OutlinedButton.styleFrom(
                foregroundColor: Theme.of(context).colorScheme.error,
              ),
            )
          else
            OutlinedButton.icon(
              onPressed: _addFriend,
              icon: const Icon(Icons.person_add_alt_1),
              label: Text(context.tr('添加好友')),
            ),
        ],
      ),
    );
  }
}
