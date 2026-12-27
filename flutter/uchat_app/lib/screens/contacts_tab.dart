import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../models/social_models.dart';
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
  List<FriendRequestItem> _requests = [];
  bool _loadingRequests = false;

  @override
  void initState() {
    super.initState();
    _tabController = TabController(length: 3, vsync: this);
    _loadRequests();
  }

  Future<void> _loadRequests() async {
    setState(() => _loadingRequests = true);
    try {
      final requests =
          await ref.read(chatRepositoryProvider).getFriendRequests();
      if (mounted) setState(() => _requests = requests);
    } catch (_) {
      // 离线时保留已有列表；下一次刷新重试。
    } finally {
      if (mounted) setState(() => _loadingRequests = false);
    }
  }

  Future<void> _refreshAll() async {
    await ref.read(contactsProvider.notifier).refresh();
    await _loadRequests();
  }

  @override
  Widget build(BuildContext context) {
    final contacts = ref.watch(contactsProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('通讯录'),
        bottom: TabBar(
          controller: _tabController,
          tabs: [
            const Tab(text: '好友'),
            const Tab(text: '群组'),
            Tab(
              text: _requests.isEmpty ? '好友申请' : '好友申请(${_requests.length})',
            ),
          ],
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: _refreshAll,
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton(
        onPressed: () {
          if (_tabController.index == 0) {
            _showAddFriendDialog();
          } else if (_tabController.index == 1) {
            _showCreateGroupDialog();
          }
        },
        tooltip: '添加',
        child: Icon(
          _tabController.index == 1 ? Icons.group_add : Icons.person_add,
        ),
      ),
      body: contacts.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(child: Text('$e')),
        data: (data) => TabBarView(
          controller: _tabController,
          children: [
            _buildFriendList(data.friends),
            _buildGroupList(data.groups),
            _buildRequestList(),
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
      onRefresh: _refreshAll,
      child: ListView.builder(
        itemCount: friends.length,
        itemBuilder: (context, index) {
          final friend = friends[index];
          return ListTile(
            leading: AvatarWidget(label: friend.username),
            title: Text(friend.username),
            subtitle: Text('ID: ${friend.userId}'),
            onTap: () => _openChat(friend.userId, friend.username, false, null),
            trailing: PopupMenuButton<String>(
              onSelected: (action) async {
                if (action == 'info') {
                  await _showFriendInfo(friend.userId);
                } else if (action == 'remove') {
                  await _removeFriend(friend);
                }
              },
              itemBuilder: (_) => const [
                PopupMenuItem(value: 'info', child: Text('查看资料')),
                PopupMenuItem(value: 'remove', child: Text('删除好友')),
              ],
            ),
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
      onRefresh: _refreshAll,
      child: ListView.builder(
        itemCount: groups.length,
        itemBuilder: (context, index) {
          final group = groups[index];
          return ListTile(
            leading: AvatarWidget(label: group.title),
            title: Text(group.title),
            subtitle: Text('ID: ${group.groupId}'),
            onTap: () => _openChat(group.groupId, group.title, true, null),
            onLongPress: () => _showGroupManageDialog(group),
            trailing: IconButton(
              tooltip: '群管理',
              icon: const Icon(Icons.manage_accounts_outlined),
              onPressed: () => _showGroupManageDialog(group),
            ),
          );
        },
      ),
    );
  }

  Widget _buildRequestList() {
    if (_loadingRequests) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_requests.isEmpty) {
      return const Center(child: Text('暂无好友申请'));
    }
    return RefreshIndicator(
      onRefresh: _loadRequests,
      child: ListView.builder(
        itemCount: _requests.length,
        itemBuilder: (context, index) {
          final request = _requests[index];
          return ListTile(
            leading: AvatarWidget(label: request.username),
            title: Text(request.username),
            subtitle: Text('ID: ${request.fromUserId}'),
            trailing: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                IconButton(
                  tooltip: '拒绝',
                  icon: const Icon(Icons.close),
                  onPressed: () => _handleRequest(request, accept: false),
                ),
                IconButton(
                  tooltip: '同意',
                  icon: const Icon(Icons.check),
                  onPressed: () => _handleRequest(request, accept: true),
                ),
              ],
            ),
          );
        },
      ),
    );
  }

  Future<void> _handleRequest(FriendRequestItem request,
      {required bool accept}) async {
    try {
      final repo = ref.read(chatRepositoryProvider);
      if (accept) {
        await repo.acceptFriendRequest(request.fromUserId);
        if (mounted) {
          AppToast.success(context, '已添加好友');
          await ref.read(contactsProvider.notifier).refresh();
        }
      } else {
        await repo.rejectFriendRequest(request.fromUserId);
      }
      await _loadRequests();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, '操作失败', detail: e.toString());
      }
    }
  }

  Future<void> _removeFriend(FriendDto friend) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('删除好友'),
        content: Text('确认删除好友 ${friend.username}？'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('删除'),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await ref.read(chatRepositoryProvider).removeFriend(friend.userId);
      if (mounted) {
        await ref.read(contactsProvider.notifier).refresh();
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, '删除失败', detail: e.toString());
      }
    }
  }

  Future<void> _showFriendInfo(int userId) async {
    try {
      final info =
          await ref.read(chatRepositoryProvider).getFriendInfo(userId);
      if (!mounted) return;
      await showDialog(
        context: context,
        builder: (context) => AlertDialog(
          title: Text(info.username),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('用户 ID: ${info.userId}'),
              const SizedBox(height: 8),
              Text('角色: ${info.role}'),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: const Text('关闭'),
            ),
          ],
        ),
      );
    } catch (e) {
      if (mounted) {
        AppToast.error(context, '加载用户资料失败', detail: e.toString());
      }
    }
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

  void _showAddFriendDialog() {
    final controller = TextEditingController();
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('添加好友'),
        content: TextField(
          controller: controller,
          decoration: const InputDecoration(
            labelText: '用户 ID',
            border: OutlineInputBorder(),
          ),
          keyboardType: TextInputType.number,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () async {
              try {
                await ref
                    .read(chatRepositoryProvider)
                    .addFriend(int.parse(controller.text.trim()));
                if (context.mounted) {
                  Navigator.pop(context);
                  AppToast.success(context, '好友申请已发送');
                }
              } catch (e) {
                if (context.mounted) {
                  AppToast.error(context, '操作失败', detail: e.toString());
                }
              }
            },
            child: const Text('发送申请'),
          ),
        ],
      ),
    );
  }

  Future<void> _showCreateGroupDialog() async {
    final nameController = TextEditingController();
    List<FriendDto> friends;
    try {
      friends =
          (await ref.read(chatRepositoryProvider).getContactsLocal()).friends;
    } catch (e) {
      if (mounted) {
        AppToast.error(context, '加载好友列表失败', detail: e.toString());
      }
      return;
    }
    final selected = <int>{};
    if (!mounted) return;
    await showDialog(
      context: context,
      builder: (context) => StatefulBuilder(
        builder: (context, setDialogState) => AlertDialog(
          title: const Text('创建群组'),
          content: SizedBox(
            width: 360,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(
                  controller: nameController,
                  decoration: const InputDecoration(
                    labelText: '群组名称',
                    border: OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 12),
                const Text('选择成员'),
                const SizedBox(height: 4),
                if (friends.isEmpty)
                  const Text('暂无好友可选')
                else
                  Flexible(
                    child: SingleChildScrollView(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          for (final friend in friends)
                            CheckboxListTile(
                              dense: true,
                              value: selected.contains(friend.userId),
                              title: Text(friend.username),
                              subtitle: Text('ID: ${friend.userId}'),
                              onChanged: (checked) {
                                setDialogState(() {
                                  if (checked == true) {
                                    selected.add(friend.userId);
                                  } else {
                                    selected.remove(friend.userId);
                                  }
                                });
                              },
                            ),
                        ],
                      ),
                    ),
                  ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: const Text('取消'),
            ),
            FilledButton(
              onPressed: () async {
                final name = nameController.text.trim();
                if (name.isEmpty) {
                  AppToast.error(context, '请输入群组名称');
                  return;
                }
                try {
                  await ref
                      .read(chatRepositoryProvider)
                      .createGroup(name, selected.toList());
                  if (context.mounted) {
                    Navigator.pop(context);
                    ref.invalidate(contactsProvider);
                    ref.invalidate(conversationsProvider);
                  }
                } catch (e) {
                  if (context.mounted) {
                    AppToast.error(context, '创建失败', detail: e.toString());
                  }
                }
              },
              child: const Text('创建'),
            ),
          ],
        ),
      ),
    );
  }

  Future<void> _showGroupManageDialog(GroupDto group) async {
    final repo = ref.read(chatRepositoryProvider);
    List<GroupMemberItem> members;
    try {
      members = await repo.getGroupMembersDetail(group.groupId);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, '加载群成员失败', detail: e.toString());
      }
      return;
    }
    final state = await repo.getStateSnapshot();
    final myId = state.userId;
    final myRole = members
        .where((m) => m.userId == myId)
        .map((m) => m.role)
        .firstOrNull ??
        'member';
    if (!mounted) return;

    await showDialog(
      context: context,
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, setDialogState) {
          Future<void> reload() async {
            final fresh = await repo.getGroupMembersDetail(group.groupId);
            setDialogState(() => members = fresh);
            ref.invalidate(contactsProvider);
          }

          return AlertDialog(
            title: Text(group.title),
            content: SizedBox(
              width: 420,
              height: 380,
              child: Column(
                children: [
                  Row(
                    children: [
                      Text('我的角色: $myRole'),
                      const Spacer(),
                      if (myRole == 'owner' || myRole == 'admin')
                        TextButton.icon(
                          icon: const Icon(Icons.edit, size: 18),
                          label: const Text('改名'),
                          onPressed: () async {
                            final controller =
                                TextEditingController(text: group.title);
                            final newTitle = await showDialog<String>(
                              context: context,
                              builder: (context) => AlertDialog(
                                title: const Text('修改群名称'),
                                content: TextField(controller: controller),
                                actions: [
                                  TextButton(
                                    onPressed: () => Navigator.pop(context),
                                    child: const Text('取消'),
                                  ),
                                  FilledButton(
                                    onPressed: () =>
                                        Navigator.pop(context, controller.text),
                                    child: const Text('保存'),
                                  ),
                                ],
                              ),
                            );
                            if (newTitle != null && newTitle.trim().isNotEmpty) {
                              try {
                                await repo.renameGroup(
                                  group.groupId,
                                  newTitle.trim(),
                                );
                                if (dialogContext.mounted) {
                                  Navigator.pop(dialogContext);
                                }
                                ref.invalidate(contactsProvider);
                              } catch (e) {
                                if (dialogContext.mounted) {
                                  AppToast.error(context, '修改失败',
                                      detail: e.toString());
                                }
                              }
                            }
                          },
                        ),
                    ],
                  ),
                  const Divider(),
                  Expanded(
                    child: members.isEmpty
                        ? const Center(child: Text('暂无成员'))
                        : ListView.builder(
                            itemCount: members.length,
                            itemBuilder: (context, index) {
                              final member = members[index];
                              final canRemove = member.userId != myId &&
                                  member.role != 'owner' &&
                                  (myRole == 'owner' ||
                                      (myRole == 'admin' &&
                                          member.role == 'member'));
                              return ListTile(
                                dense: true,
                                leading: AvatarWidget(label: member.username),
                                title: Text(member.username),
                                subtitle: Text(
                                  'ID: ${member.userId} · ${member.role}',
                                ),
                                trailing: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    if (myRole == 'owner' &&
                                        member.userId != myId &&
                                        member.role != 'owner')
                                      IconButton(
                                        tooltip: member.role == 'admin'
                                            ? '取消管理员'
                                            : '设为管理员',
                                        icon: Icon(
                                          member.role == 'admin'
                                              ? Icons.star
                                              : Icons.star_border,
                                        ),
                                        onPressed: () async {
                                          try {
                                            await repo.setGroupRole(
                                              group.groupId,
                                              member.userId,
                                              member.role == 'admin'
                                                  ? 'member'
                                                  : 'admin',
                                            );
                                            await reload();
                                          } catch (e) {
                                            if (context.mounted) {
                                              AppToast.error(
                                                context,
                                                '设置角色失败',
                                                detail: e.toString(),
                                              );
                                            }
                                          }
                                        },
                                      ),
                                    if (canRemove)
                                      IconButton(
                                        tooltip: '移出群聊',
                                        icon: const Icon(Icons.person_remove),
                                        onPressed: () async {
                                          try {
                                            await repo.removeGroupMember(
                                              group.groupId,
                                              member.userId,
                                            );
                                            await reload();
                                          } catch (e) {
                                            if (context.mounted) {
                                              AppToast.error(
                                                context,
                                                '移除失败',
                                                detail: e.toString(),
                                              );
                                            }
                                          }
                                        },
                                      ),
                                  ],
                                ),
                              );
                            },
                          ),
                  ),
                ],
              ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(dialogContext),
                child: const Text('关闭'),
              ),
            ],
          );
        },
      ),
    );
  }

  @override
  void dispose() {
    _tabController.dispose();
    super.dispose();
  }
}
