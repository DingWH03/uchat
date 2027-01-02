import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'chat_screen.dart';

class CreateGroupScreen extends ConsumerStatefulWidget {
  const CreateGroupScreen({super.key});

  @override
  ConsumerState<CreateGroupScreen> createState() => _CreateGroupScreenState();
}

class _CreateGroupScreenState extends ConsumerState<CreateGroupScreen> {
  final _nameController = TextEditingController();
  final _searchController = TextEditingController();
  final Set<int> _selected = {};
  bool _creating = false;
  String _filter = '';

  @override
  void dispose() {
    _nameController.dispose();
    _searchController.dispose();
    super.dispose();
  }

  Future<void> _create() async {
    final name = _nameController.text.trim();
    if (name.isEmpty) {
      AppToast.error(context, context.tr('群名称不能为空'));
      return;
    }
    setState(() => _creating = true);
    try {
      final groupId = await ref
          .read(chatRepositoryProvider)
          .createGroup(name, _selected.toList());
      if (!mounted) return;
      ref.invalidate(contactsProvider);
      ref.invalidate(conversationsProvider);
      AppToast.success(context, context.tr('创建成功'));
      Navigator.of(context).pushReplacement(
        MaterialPageRoute(
          builder: (_) =>
              ChatScreen(peerId: groupId, peerName: name, isGroup: true),
        ),
      );
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('创建失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _creating = false);
    }
  }

  List<FriendDto> _filteredFriends(List<FriendDto> friends) {
    final q = _filter.trim().toLowerCase();
    if (q.isEmpty) return friends;
    return friends
        .where(
          (f) =>
              f.username.toLowerCase().contains(q) ||
              f.userId.toString().contains(q),
        )
        .toList();
  }

  @override
  Widget build(BuildContext context) {
    final contactsAsync = ref.watch(contactsProvider);
    return Scaffold(
      appBar: AppBar(
        title: Text(context.tr('创建群聊')),
        actions: [
          TextButton(
            onPressed: _creating ? null : _create,
            child: Text(context.tr('创建')),
          ),
        ],
      ),
      body: contactsAsync.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(child: Text('$e')),
        data: (contacts) {
          final selectedFriends = contacts.friends
              .where((f) => _selected.contains(f.userId))
              .toList();
          final filtered = _filteredFriends(contacts.friends);
          return Column(
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 8),
                child: TextField(
                  controller: _nameController,
                  decoration: InputDecoration(
                    labelText: context.tr('群名称'),
                    prefixIcon: const Icon(Icons.group_outlined),
                  ),
                  onChanged: (_) => setState(() {}),
                ),
              ),
              if (selectedFriends.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: Wrap(
                      spacing: 8,
                      runSpacing: 4,
                      children: [
                        for (final friend in selectedFriends)
                          InputChip(
                            avatar: AvatarWidget(
                              label: friend.username,
                              radius: 12,
                            ),
                            label: Text(friend.username),
                            onDeleted: () =>
                                setState(() => _selected.remove(friend.userId)),
                          ),
                      ],
                    ),
                  ),
                ),
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
                child: TextField(
                  controller: _searchController,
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
                padding: const EdgeInsets.symmetric(
                  horizontal: 16,
                  vertical: 8,
                ),
                child: Row(
                  children: [
                    Text(
                      '${context.tr('选择成员')} (${_selected.length})',
                      style: Theme.of(context).textTheme.titleSmall,
                    ),
                    const Spacer(),
                    if (_selected.isNotEmpty)
                      TextButton(
                        onPressed: () => setState(_selected.clear),
                        child: Text(context.tr('清除')),
                      ),
                  ],
                ),
              ),
              Expanded(
                child: filtered.isEmpty
                    ? Center(child: Text(context.tr('暂无好友可选')))
                    : ListView.builder(
                        itemCount: filtered.length,
                        itemBuilder: (context, index) {
                          final friend = filtered[index];
                          final selected = _selected.contains(friend.userId);
                          return CheckboxListTile(
                            value: selected,
                            secondary: AvatarWidget(label: friend.username),
                            title: Text(friend.username),
                            subtitle: Text('ID: ${friend.userId}'),
                            onChanged: (checked) {
                              setState(() {
                                if (checked == true) {
                                  _selected.add(friend.userId);
                                } else {
                                  _selected.remove(friend.userId);
                                }
                              });
                            },
                          );
                        },
                      ),
              ),
            ],
          );
        },
      ),
    );
  }
}
