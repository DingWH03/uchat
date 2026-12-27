import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'chat_screen.dart';

class ContactsTab extends ConsumerStatefulWidget {
  const ContactsTab({super.key});

  @override
  ConsumerState<ContactsTab> createState() => _ContactsTabState();
}

class _ContactsTabState extends ConsumerState<ContactsTab>
    with SingleTickerProviderStateMixin {
  late final TabController _tabController;

  @override
  void initState() {
    super.initState();
    _tabController = TabController(length: 2, vsync: this);
  }

  @override
  Widget build(BuildContext context) {
    final contacts = ref.watch(contactsProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('通讯录'),
        bottom: TabBar(
          controller: _tabController,
          tabs: const [
            Tab(text: '好友'),
            Tab(text: '群组'),
          ],
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: () => ref.read(contactsProvider.notifier).refresh(),
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton(
        onPressed: _showAddDialog,
        child: const Icon(Icons.person_add),
      ),
      body: contacts.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(child: Text('$e')),
        data: (data) => TabBarView(
          controller: _tabController,
          children: [
            _buildFriendList(data.friends),
            _buildGroupList(data.groups),
          ],
        ),
      ),
    );
  }

  Widget _buildFriendList(List<FriendDto> friends) {
    if (friends.isEmpty) {
      return const Center(child: Text('暂无好友'));
    }
    return RefreshIndicator(
      onRefresh: () => ref.read(contactsProvider.notifier).refresh(),
      child: ListView.builder(
        itemCount: friends.length,
        itemBuilder: (context, index) {
          final friend = friends[index];
          return ListTile(
            leading: AvatarWidget(label: friend.username),
            title: Text(friend.username),
            subtitle: Text('ID: ${friend.userId}'),
            onTap: () => _openChat(friend.userId, friend.username, false, null),
          );
        },
      ),
    );
  }

  Widget _buildGroupList(List<GroupDto> groups) {
    if (groups.isEmpty) {
      return const Center(child: Text('暂无群组'));
    }
    return RefreshIndicator(
      onRefresh: () => ref.read(contactsProvider.notifier).refresh(),
      child: ListView.builder(
        itemCount: groups.length,
        itemBuilder: (context, index) {
          final group = groups[index];
          return ListTile(
            leading: AvatarWidget(label: group.title),
            title: Text(group.title),
            subtitle: Text('ID: ${group.groupId}'),
            onTap: () => _openChat(group.groupId, group.title, true, null),
          );
        },
      ),
    );
  }

  void _openChat(int peerId, String name, bool isGroup, String? avatarPath) {
    Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => ChatScreen(
          peerId: peerId,
          peerName: name,
          isGroup: isGroup,
          avatarPath: avatarPath,
        ),
      ),
    );
  }

  void _showAddDialog() {
    final controller = TextEditingController();
    final isFriendTab = _tabController.index == 0;

    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(isFriendTab ? '添加好友' : '创建群组'),
        content: TextField(
          controller: controller,
          decoration: InputDecoration(
            labelText: isFriendTab ? '用户 ID' : '群组名称',
            border: const OutlineInputBorder(),
          ),
          keyboardType: isFriendTab ? TextInputType.number : TextInputType.text,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () async {
              try {
                if (isFriendTab) {
                  await ref
                      .read(chatRepositoryProvider)
                      .addFriend(int.parse(controller.text));
                } else {
                  await ref
                      .read(chatRepositoryProvider)
                      .createGroup(controller.text, []);
                }
                if (context.mounted) {
                  Navigator.pop(context);
                  ref.invalidate(contactsProvider);
                  ref.invalidate(conversationsProvider);
                }
              } catch (e) {
                if (context.mounted) {
                  AppToast.error(context, '操作失败', detail: e.toString());
                }
              }
            },
            child: const Text('确定'),
          ),
        ],
      ),
    );
  }

  @override
  void dispose() {
    _tabController.dispose();
    super.dispose();
  }
}
