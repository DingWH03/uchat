import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/avatar_widget.dart';
import 'add_friend_screen.dart';
import 'add_group_screen.dart';
import 'chat_screen.dart';
import 'create_group_screen.dart';
import 'friend_profile_screen.dart';
import 'friend_requests_screen.dart';
import 'groups_screen.dart';

class ContactsTab extends ConsumerStatefulWidget {
  const ContactsTab({super.key});

  @override
  ConsumerState<ContactsTab> createState() => _ContactsTabState();
}

class _ContactsTabState extends ConsumerState<ContactsTab> {
  String _filter = '';

  Future<void> _refreshAll() async {
    await ref.read(contactsProvider.notifier).refresh();
    await ref.read(friendRequestsProvider.notifier).refresh();
  }

  void _push(Widget page) {
    Navigator.of(context).push(MaterialPageRoute(builder: (_) => page));
  }

  Widget _quickActions(BuildContext context, ContactListDto data) {
    final overview = ref.watch(friendRequestsProvider).asData?.value;
    final pending = overview?.incoming.length ?? 0;
    return Card(
      margin: const EdgeInsets.fromLTRB(12, 8, 12, 8),
      clipBehavior: Clip.antiAlias,
      child: Column(
        children: [
          ListTile(
            leading: pending > 0
                ? Badge(
                    label: Text('$pending'),
                    child: const Icon(Icons.person_add_alt_1_outlined),
                  )
                : const Icon(Icons.person_add_alt_1_outlined),
            title: Text(context.tr('新的朋友')),
            subtitle: Text(
              pending > 0
                  ? '$pending 条${context.tr('待处理')}'
                  : context.tr('好友申请与历史记录'),
            ),
            trailing: const Icon(Icons.chevron_right),
            onTap: () => _push(const FriendRequestsScreen()),
          ),
          const Divider(height: 1),
          ListTile(
            leading: const Icon(Icons.person_add_outlined),
            title: Text(context.tr('添加好友')),
            subtitle: Text(context.tr('通过用户 ID 添加好友')),
            trailing: const Icon(Icons.chevron_right),
            onTap: () => _push(const AddFriendScreen()),
          ),
          const Divider(height: 1),
          ListTile(
            leading: const Icon(Icons.groups_outlined),
            title: Text(context.tr('我的群聊')),
            subtitle: Text('${data.groups.length} ${context.tr('群聊')}'),
            trailing: const Icon(Icons.chevron_right),
            onTap: () => _push(const GroupsScreen()),
          ),
          const Divider(height: 1),
          ListTile(
            leading: const Icon(Icons.group_add_outlined),
            title: Text(context.tr('加入群聊')),
            subtitle: Text(context.tr('通过群号申请加入')),
            trailing: const Icon(Icons.chevron_right),
            onTap: () => _push(const AddGroupScreen()),
          ),
        ],
      ),
    );
  }

  Widget _friendTile(FriendDto friend) {
    return ListTile(
      leading: AvatarWidget(label: friend.username),
      title: Text(friend.username),
      subtitle: Text('ID: ${friend.userId}'),
      onTap: () async {
        await Navigator.of(context).push(
          MaterialPageRoute(
            builder: (_) => FriendProfileScreen(
              userId: friend.userId,
              initialUsername: friend.username,
            ),
          ),
        );
        if (mounted) ref.invalidate(contactsProvider);
      },
      trailing: IconButton(
        tooltip: context.tr('发消息'),
        icon: const Icon(Icons.chat_bubble_outline),
        onPressed: () => Navigator.of(context).push(
          MaterialPageRoute(
            builder: (_) => ChatScreen(
              peerId: friend.userId,
              peerName: friend.username,
              isGroup: false,
            ),
          ),
        ),
      ),
    );
  }

  List<Widget> _friendList(BuildContext context, List<FriendDto> friends) {
    final q = _filter.trim().toLowerCase();
    final filtered = q.isEmpty
        ? [...friends]
        : friends
              .where(
                (f) =>
                    f.username.toLowerCase().contains(q) ||
                    f.userId.toString().contains(q),
              )
              .toList();
    filtered.sort((a, b) => a.username.compareTo(b.username));
    final children = <Widget>[];
    String? currentLetter;
    for (final friend in filtered) {
      final letter = friend.username.isEmpty
          ? '#'
          : friend.username.characters.first.toUpperCase();
      if (letter != currentLetter) {
        currentLetter = letter;
        children.add(
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 12, 20, 4),
            child: Text(
              letter,
              style: Theme.of(context).textTheme.labelLarge?.copyWith(
                color: Theme.of(context).colorScheme.primary,
              ),
            ),
          ),
        );
      }
      children.add(_friendTile(friend));
    }
    return children;
  }

  @override
  Widget build(BuildContext context) {
    final contacts = ref.watch(contactsProvider);

    return Scaffold(
      appBar: AppBar(
        title: Text(context.tr('通讯录')),
        actions: [
          PopupMenuButton<String>(
            tooltip: context.tr('添加'),
            icon: const Icon(Icons.add),
            onSelected: (value) {
              switch (value) {
                case 'add_friend':
                  _push(const AddFriendScreen());
                case 'create_group':
                  _push(const CreateGroupScreen());
                case 'join_group':
                  _push(const AddGroupScreen());
              }
            },
            itemBuilder: (context) => [
              PopupMenuItem(
                value: 'add_friend',
                child: ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.person_add_alt_1),
                  title: Text(context.tr('添加好友')),
                ),
              ),
              PopupMenuItem(
                value: 'create_group',
                child: ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.group_add_outlined),
                  title: Text(context.tr('创建群聊')),
                ),
              ),
              PopupMenuItem(
                value: 'join_group',
                child: ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.login),
                  title: Text(context.tr('加入群聊')),
                ),
              ),
            ],
          ),
        ],
      ),
      body: contacts.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(child: Text('$e')),
        data: (data) {
          final friendSection = <Widget>[
            if (data.friends.isNotEmpty)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
                child: TextField(
                  decoration: InputDecoration(
                    hintText: context.tr('搜索'),
                    prefixIcon: const Icon(Icons.search),
                    isDense: true,
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(24),
                    ),
                  ),
                  onChanged: (value) => setState(() => _filter = value),
                ),
              ),
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 12, 20, 4),
              child: Text(
                '${context.tr('好友')} (${data.friends.length})',
                style: Theme.of(context).textTheme.titleSmall,
              ),
            ),
            if (data.friends.isEmpty)
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 16, 20, 24),
                child: Text(context.tr('暂无好友，点击上方添加入口添加好友')),
              )
            else
              ..._friendList(context, data.friends),
            const SizedBox(height: 24),
          ];
          return RefreshIndicator(
            onRefresh: _refreshAll,
            child: ListView(
              physics: const AlwaysScrollableScrollPhysics(),
              children: [_quickActions(context, data), ...friendSection],
            ),
          );
        },
      ),
    );
  }
}
