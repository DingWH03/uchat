import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/avatar_widget.dart';
import 'add_group_screen.dart';
import 'chat_screen.dart';
import 'create_group_screen.dart';
import 'group_info_screen.dart';

class GroupsScreen extends ConsumerStatefulWidget {
  const GroupsScreen({super.key});

  @override
  ConsumerState<GroupsScreen> createState() => _GroupsScreenState();
}

class _GroupsScreenState extends ConsumerState<GroupsScreen> {
  String _filter = '';

  Future<void> _openCreate() async {
    await Navigator.of(
      context,
    ).push(MaterialPageRoute(builder: (_) => const CreateGroupScreen()));
    if (mounted) ref.invalidate(contactsProvider);
  }

  Future<void> _openJoin() async {
    await Navigator.of(
      context,
    ).push(MaterialPageRoute(builder: (_) => const AddGroupScreen()));
    if (mounted) ref.invalidate(contactsProvider);
  }

  List<GroupDto> _filtered(List<GroupDto> groups) {
    final q = _filter.trim().toLowerCase();
    if (q.isEmpty) return groups;
    return groups
        .where(
          (g) =>
              g.title.toLowerCase().contains(q) ||
              g.groupId.toString().contains(q),
        )
        .toList();
  }

  @override
  Widget build(BuildContext context) {
    final contactsAsync = ref.watch(contactsProvider);
    return Scaffold(
      appBar: AppBar(
        title: Text(context.tr('群聊')),
        actions: [
          PopupMenuButton<String>(
            tooltip: context.tr('添加'),
            icon: const Icon(Icons.add),
            onSelected: (value) {
              if (value == 'create') _openCreate();
              if (value == 'join') _openJoin();
            },
            itemBuilder: (context) => [
              PopupMenuItem(
                value: 'create',
                child: ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.group_add_outlined),
                  title: Text(context.tr('创建群聊')),
                ),
              ),
              PopupMenuItem(
                value: 'join',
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
      body: contactsAsync.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(child: Text('$e')),
        data: (contacts) {
          final groups = _filtered(contacts.groups);
          return Column(
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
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
              Expanded(
                child: RefreshIndicator(
                  onRefresh: () =>
                      ref.read(contactsProvider.notifier).refresh(),
                  child: contacts.groups.isEmpty
                      ? ListView(
                          physics: const AlwaysScrollableScrollPhysics(),
                          padding: const EdgeInsets.symmetric(vertical: 80),
                          children: [
                            Icon(
                              Icons.groups_outlined,
                              size: 64,
                              color: Theme.of(context).colorScheme.outline,
                            ),
                            const SizedBox(height: 16),
                            Center(child: Text(context.tr('暂无群组'))),
                            const SizedBox(height: 20),
                            Row(
                              mainAxisAlignment: MainAxisAlignment.center,
                              children: [
                                FilledButton.tonalIcon(
                                  onPressed: _openCreate,
                                  icon: const Icon(Icons.add),
                                  label: Text(context.tr('创建群聊')),
                                ),
                                const SizedBox(width: 12),
                                FilledButton.tonalIcon(
                                  onPressed: _openJoin,
                                  icon: const Icon(Icons.login),
                                  label: Text(context.tr('加入群聊')),
                                ),
                              ],
                            ),
                          ],
                        )
                      : groups.isEmpty
                      ? ListView(
                          physics: const AlwaysScrollableScrollPhysics(),
                          padding: const EdgeInsets.symmetric(vertical: 80),
                          children: [
                            Center(child: Text(context.tr('未找到相关结果'))),
                          ],
                        )
                      : ListView.separated(
                          physics: const AlwaysScrollableScrollPhysics(),
                          padding: const EdgeInsets.symmetric(vertical: 8),
                          itemCount: groups.length,
                          separatorBuilder: (_, _) => const Divider(height: 1),
                          itemBuilder: (context, index) {
                            final group = groups[index];
                            return ListTile(
                              leading: AvatarWidget(label: group.title),
                              title: Text(group.title),
                              subtitle: Text(
                                '${context.tr('群号')}: ${group.groupId}',
                              ),
                              onTap: () async {
                                await Navigator.of(context).push(
                                  MaterialPageRoute(
                                    builder: (_) => GroupInfoScreen(
                                      groupId: group.groupId,
                                      groupName: group.title,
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
                                      peerId: group.groupId,
                                      peerName: group.title,
                                      isGroup: true,
                                    ),
                                  ),
                                ),
                              ),
                            );
                          },
                        ),
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}
