import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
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
      final requests = await ref
          .read(chatRepositoryProvider)
          .getFriendRequests();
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
        title: Text(context.tr('通讯录')),
        bottom: TabBar(
          controller: _tabController,
          tabs: [
            Tab(text: context.tr('好友')),
            Tab(text: context.tr('群组')),
            Tab(
              text: _requests.isEmpty
                  ? context.tr('好友申请')
                  : '好友申请(${_requests.length})',
            ),
          ],
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.login),
            tooltip: context.tr('加入群聊'),
            onPressed: _showJoinGroupDialog,
          ),
          IconButton(icon: const Icon(Icons.refresh), onPressed: _refreshAll),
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
        tooltip: context.tr('添加'),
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
      return Center(child: Text(context.tr('暂无好友')));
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
              itemBuilder: (_) => [
                PopupMenuItem(value: 'info', child: Text(context.tr('查看资料'))),
                PopupMenuItem(value: 'remove', child: Text(context.tr('删除好友'))),
              ],
            ),
          );
        },
      ),
    );
  }

  Widget _buildGroupList(List<GroupDto> groups) {
    if (groups.isEmpty) {
      return Center(child: Text(context.tr('暂无群组')));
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
              tooltip: context.tr('群管理'),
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
      return Center(child: Text(context.tr('暂无好友申请')));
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
                  tooltip: context.tr('拒绝'),
                  icon: const Icon(Icons.close),
                  onPressed: () => _handleRequest(request, accept: false),
                ),
                IconButton(
                  tooltip: context.tr('同意'),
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

  Future<void> _handleRequest(
    FriendRequestItem request, {
    required bool accept,
  }) async {
    try {
      final repo = ref.read(chatRepositoryProvider);
      if (accept) {
        await repo.acceptFriendRequest(request.fromUserId);
        if (mounted) {
          AppToast.success(context, context.tr('已添加好友'));
          await ref.read(contactsProvider.notifier).refresh();
        }
      } else {
        await repo.rejectFriendRequest(request.fromUserId);
      }
      await _loadRequests();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  Future<void> _removeFriend(FriendDto friend) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('删除好友')),
        content: Text('确认删除好友 ${friend.username}？'),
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
      await ref.read(chatRepositoryProvider).removeFriend(friend.userId);
      if (mounted) {
        await ref.read(contactsProvider.notifier).refresh();
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('删除失败'), detail: e.toString());
      }
    }
  }

  Future<void> _showFriendInfo(int userId) async {
    try {
      final info = await ref.read(chatRepositoryProvider).getFriendInfo(userId);
      if (!mounted) return;
      await showDialog(
        context: context,
        builder: (context) => AlertDialog(
          title: Text(info.username),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('${context.tr('用户 ID')}: ${info.userId}'),
              const SizedBox(height: 8),
              Text('${context.tr('用户')}: ${info.role}'),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: Text(context.tr('关闭')),
            ),
          ],
        ),
      );
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载用户资料失败'), detail: e.toString());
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
        title: Text(context.tr('添加好友')),
        content: TextField(
          controller: controller,
          decoration: InputDecoration(
            labelText: context.tr('用户 ID'),
            border: OutlineInputBorder(),
          ),
          keyboardType: TextInputType.number,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () async {
              try {
                await ref
                    .read(chatRepositoryProvider)
                    .addFriend(int.parse(controller.text.trim()));
                if (context.mounted) {
                  Navigator.pop(context);
                  AppToast.success(context, context.tr('好友申请已发送'));
                }
              } catch (e) {
                if (context.mounted) {
                  AppToast.error(
                    context,
                    context.tr('操作失败'),
                    detail: e.toString(),
                  );
                }
              }
            },
            child: Text(context.tr('发送申请')),
          ),
        ],
      ),
    );
  }

  void _showJoinGroupDialog() {
    final controller = TextEditingController();
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('加入群聊')),
        content: TextField(
          controller: controller,
          decoration: InputDecoration(
            labelText: context.tr('群组 ID'),
            border: const OutlineInputBorder(),
          ),
          keyboardType: TextInputType.number,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () async {
              final groupId = int.tryParse(controller.text.trim());
              if (groupId == null) {
                AppToast.error(context, context.tr('请输入有效的群组 ID'));
                return;
              }
              try {
                await ref.read(chatRepositoryProvider).joinGroup(groupId);
                if (context.mounted) {
                  Navigator.pop(context);
                  AppToast.success(context, context.tr('申请已提交'));
                }
              } catch (e) {
                if (context.mounted) {
                  AppToast.error(
                    context,
                    context.tr('操作失败'),
                    detail: e.toString(),
                  );
                }
              }
            },
            child: Text(context.tr('发送申请')),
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
        AppToast.error(context, context.tr('加载好友列表失败'), detail: e.toString());
      }
      return;
    }
    final selected = <int>{};
    if (!mounted) return;
    await showDialog(
      context: context,
      builder: (context) => StatefulBuilder(
        builder: (context, setDialogState) => AlertDialog(
          title: Text(context.tr('创建群组')),
          content: SizedBox(
            width: 360,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(
                  controller: nameController,
                  decoration: InputDecoration(
                    labelText: context.tr('群组名称'),
                    border: OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 12),
                Text(context.tr('选择成员')),
                const SizedBox(height: 4),
                if (friends.isEmpty)
                  Text(context.tr('暂无好友可选'))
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
              child: Text(context.tr('取消')),
            ),
            FilledButton(
              onPressed: () async {
                final name = nameController.text.trim();
                if (name.isEmpty) {
                  AppToast.error(context, context.tr('请输入群组名称'));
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
                    AppToast.error(
                      context,
                      context.tr('创建失败'),
                      detail: e.toString(),
                    );
                  }
                }
              },
              child: Text(context.tr('创建')),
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
        AppToast.error(context, context.tr('加载群成员失败'), detail: e.toString());
      }
      return;
    }
    final state = await repo.getStateSnapshot();
    final myId = state.userId;
    final myRole =
        members.where((m) => m.userId == myId).map((m) => m.role).firstOrNull ??
        'member';
    final isManager = myRole == 'owner' || myRole == 'admin';
    String announcement = '';
    bool muteAll = false;
    List<GroupJoinRequestItem> requests = [];
    try {
      final info = await repo.getGroupInfo(group.groupId);
      announcement = info.announcement;
      muteAll = info.muteAll;
      if (isManager) {
        requests = await repo.getGroupJoinRequests(group.groupId);
      }
    } catch (_) {
      // 公告/申请加载失败不阻塞群成员管理。
    }
    if (!mounted) return;

    await showDialog(
      context: context,
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, setDialogState) {
          Future<void> reload() async {
            final fresh = await repo.getGroupMembersDetail(group.groupId);
            var freshRequests = requests;
            String freshAnnouncement = announcement;
            var freshMuteAll = muteAll;
            try {
              final info = await repo.getGroupInfo(group.groupId);
              freshAnnouncement = info.announcement;
              freshMuteAll = info.muteAll;
              if (isManager) {
                freshRequests = await repo.getGroupJoinRequests(group.groupId);
              }
            } catch (_) {}
            setDialogState(() {
              members = fresh;
              requests = freshRequests;
              announcement = freshAnnouncement;
              muteAll = freshMuteAll;
            });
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
                      Text('${context.tr('我的角色')}: $myRole'),
                      const Spacer(),
                      TextButton.icon(
                        icon: const Icon(Icons.folder_outlined, size: 18),
                        label: Text(context.tr('群文件')),
                        onPressed: () async {
                          try {
                            final files = await repo.getGroupFiles(
                              groupId: group.groupId,
                            );
                            if (!context.mounted) return;
                            await showDialog<void>(
                              context: context,
                              builder: (context) => AlertDialog(
                                title: Text(context.tr('群文件')),
                                content: SizedBox(
                                  width: 420,
                                  height: 360,
                                  child: files.isEmpty
                                      ? Center(child: Text(context.tr('暂无群文件')))
                                      : ListView.builder(
                                          itemCount: files.length,
                                          itemBuilder: (context, index) {
                                            final file = files[index];
                                            return ListTile(
                                              dense: true,
                                              leading: const Icon(
                                                Icons
                                                    .insert_drive_file_outlined,
                                              ),
                                              title: Text(file.fileName),
                                              subtitle: SelectableText(
                                                '${file.senderUsername} · ${file.messageType}\n${file.url}',
                                                style: Theme.of(
                                                  context,
                                                ).textTheme.bodySmall,
                                              ),
                                              trailing: IconButton(
                                                tooltip: context.tr('删除'),
                                                icon: const Icon(
                                                  Icons.delete_outline,
                                                ),                                                onPressed: () async {
                                                  final dialogContext = context;
                                                  final outerContext = this.context;
                                                  final messenger = ScaffoldMessenger.of(outerContext);
                                                  final okLabel = outerContext.tr('已删除群文件');
                                                  final failTitle = outerContext.tr('删除失败');
                                                  try {
                                                    await repo.deleteGroupFile(group.groupId, file.messageId);
                                                    if (dialogContext.mounted) {
                                                      Navigator.pop(dialogContext);
                                                    }
                                                    messenger.showSnackBar(SnackBar(content: Text(okLabel)));
                                                  } catch (e) {
                                                    if (outerContext.mounted) {
                                                      AppToast.error(outerContext, failTitle, detail: e.toString());
                                                    }
                                                  }
                                                },
                                              ),
                                            );
                                          },
                                        ),
                                ),
                                actions: [
                                  TextButton(
                                    onPressed: () => Navigator.pop(context),
                                    child: Text(context.tr('关闭')),
                                  ),
                                ],
                              ),
                            );
                          } catch (e) {
                            if (context.mounted) {
                              AppToast.error(
                                context,
                                context.tr('加载失败'),
                                detail: e.toString(),
                              );
                            }
                          }
                        },
                      ),
                      if (isManager)
                        TextButton.icon(
                          icon: const Icon(Icons.campaign_outlined, size: 18),
                          label: Text(context.tr('公告')),
                          onPressed: () async {
                            final controller = TextEditingController(
                              text: announcement,
                            );
                            final newAnnouncement = await showDialog<String>(
                              context: context,
                              builder: (context) => AlertDialog(
                                title: Text(context.tr('修改群公告')),
                                content: TextField(
                                  controller: controller,
                                  maxLines: 4,
                                  maxLength: 500,
                                  decoration: InputDecoration(
                                    hintText: context.tr('输入群公告'),
                                    border: const OutlineInputBorder(),
                                  ),
                                ),
                                actions: [
                                  TextButton(
                                    onPressed: () => Navigator.pop(context),
                                    child: Text(context.tr('取消')),
                                  ),
                                  FilledButton(
                                    onPressed: () =>
                                        Navigator.pop(context, controller.text),
                                    child: Text(context.tr('保存')),
                                  ),
                                ],
                              ),
                            );
                            if (newAnnouncement != null) {
                              try {
                                await repo.updateGroupAnnouncement(
                                  group.groupId,
                                  newAnnouncement.trim(),
                                );
                                await reload();
                              } catch (e) {
                                if (context.mounted) {
                                  AppToast.error(
                                    context,
                                    context.tr('修改失败'),
                                    detail: e.toString(),
                                  );
                                }
                              }
                            }
                          },
                        ),
                      if (myRole == 'owner' || myRole == 'admin')
                        TextButton.icon(
                          icon: const Icon(Icons.edit, size: 18),
                          label: Text(context.tr('改名')),
                          onPressed: () async {
                            final controller = TextEditingController(
                              text: group.title,
                            );
                            final newTitle = await showDialog<String>(
                              context: context,
                              builder: (context) => AlertDialog(
                                title: Text(context.tr('修改群名称')),
                                content: TextField(controller: controller),
                                actions: [
                                  TextButton(
                                    onPressed: () => Navigator.pop(context),
                                    child: Text(context.tr('取消')),
                                  ),
                                  FilledButton(
                                    onPressed: () =>
                                        Navigator.pop(context, controller.text),
                                    child: Text(context.tr('保存')),
                                  ),
                                ],
                              ),
                            );
                            if (newTitle != null &&
                                newTitle.trim().isNotEmpty) {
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
                                  AppToast.error(
                                    context,
                                    context.tr('修改失败'),
                                    detail: e.toString(),
                                  );
                                }
                              }
                            }
                          },
                        ),
                    ],
                  ),
                  if (announcement.trim().isNotEmpty)
                    Container(
                      width: double.infinity,
                      padding: const EdgeInsets.all(8),
                      margin: const EdgeInsets.only(bottom: 6),
                      decoration: BoxDecoration(
                        color: Theme.of(context).colorScheme.secondaryContainer,
                        borderRadius: BorderRadius.circular(8),
                      ),
                      child: Text(
                        '${context.tr('群公告')}: ${announcement.trim()}',
                        maxLines: 3,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    ),
                  if (isManager)
                    SwitchListTile(
                      dense: true,
                      contentPadding: EdgeInsets.zero,
                      title: Text(context.tr('全员禁言')),
                      value: muteAll,
                      onChanged: (value) async {
                        try {
                          await repo.setGroupMuteAll(group.groupId, value);
                          await reload();
                        } catch (e) {
                          if (context.mounted) {
                            AppToast.error(
                              context,
                              context.tr('操作失败'),
                              detail: e.toString(),
                            );
                          }
                        }
                      },
                    ),
                  if (isManager && requests.isNotEmpty) ...[
                    Align(
                      alignment: Alignment.centerLeft,
                      child: Text(
                        '${context.tr('待审批申请')} (${requests.length})',
                        style: Theme.of(context).textTheme.labelMedium,
                      ),
                    ),
                    const SizedBox(height: 4),
                    SizedBox(
                      height: 110,
                      child: ListView.builder(
                        itemCount: requests.length,
                        itemBuilder: (context, index) {
                          final request = requests[index];
                          return ListTile(
                            dense: true,
                            leading: AvatarWidget(label: request.username),
                            title: Text(request.username),
                            subtitle: Text('ID: ${request.userId}'),
                            trailing: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                IconButton(
                                  tooltip: context.tr('拒绝'),
                                  icon: const Icon(Icons.close),
                                  onPressed: () async {
                                    try {
                                      await repo.reviewGroupJoinRequest(
                                        group.groupId,
                                        request.userId,
                                        false,
                                      );
                                      await reload();
                                    } catch (e) {
                                      if (context.mounted) {
                                        AppToast.error(
                                          context,
                                          context.tr('操作失败'),
                                          detail: e.toString(),
                                        );
                                      }
                                    }
                                  },
                                ),
                                IconButton(
                                  tooltip: context.tr('同意'),
                                  icon: const Icon(Icons.check),
                                  onPressed: () async {
                                    try {
                                      await repo.reviewGroupJoinRequest(
                                        group.groupId,
                                        request.userId,
                                        true,
                                      );
                                      await reload();
                                    } catch (e) {
                                      if (context.mounted) {
                                        AppToast.error(
                                          context,
                                          context.tr('操作失败'),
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
                    const Divider(),
                  ],
                  Expanded(
                    child: members.isEmpty
                        ? Center(child: Text(context.tr('暂无成员')))
                        : ListView.builder(
                            itemCount: members.length,
                            itemBuilder: (context, index) {
                              final member = members[index];
                              final canRemove =
                                  member.userId != myId &&
                                  member.role != 'owner' &&
                                  (myRole == 'owner' ||
                                      (myRole == 'admin' &&
                                          member.role == 'member'));
                              final canMute =
                                  isManager &&
                                  member.userId != myId &&
                                  member.role != 'owner' &&
                                  !(myRole == 'admin' &&
                                      member.role == 'admin');
                              return ListTile(
                                dense: true,
                                leading: AvatarWidget(label: member.username),
                                title: Text(member.username),
                                subtitle: Text(
                                  'ID: ${member.userId} · ${member.role}'
                                  '${member.isMuted ? ' · ${context.tr('禁言')}' : ''}',
                                ),
                                trailing: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    if (canMute)
                                      IconButton(
                                        tooltip: member.isMuted
                                            ? context.tr('解除禁言')
                                            : context.tr('禁言'),
                                        icon: Icon(
                                          member.isMuted
                                              ? Icons.volume_off
                                              : Icons.volume_mute_outlined,
                                        ),
                                        onPressed: () async {
                                          final seconds =
                                              await showModalBottomSheet<int>(
                                                context: context,
                                                builder: (context) => SafeArea(
                                                  child: Column(
                                                    mainAxisSize:
                                                        MainAxisSize.min,
                                                    children: [
                                                      if (member.isMuted)
                                                        ListTile(
                                                          leading: const Icon(
                                                            Icons.volume_up,
                                                          ),
                                                          title: Text(
                                                            context.tr('解除禁言'),
                                                          ),
                                                          onTap: () =>
                                                              Navigator.pop(
                                                                context,
                                                                0,
                                                              ),
                                                        ),
                                                      for (final entry
                                                          in const [
                                                            ('1小时', 3600),
                                                            ('24小时', 86400),
                                                            ('7天', 604800),
                                                          ])
                                                        ListTile(
                                                          leading: const Icon(
                                                            Icons
                                                                .timer_outlined,
                                                          ),
                                                          title: Text(
                                                            context.tr(
                                                              entry.$1,
                                                            ),
                                                          ),
                                                          onTap: () =>
                                                              Navigator.pop(
                                                                context,
                                                                entry.$2,
                                                              ),
                                                        ),
                                                    ],
                                                  ),
                                                ),
                                              );
                                          if (seconds == null) return;
                                          try {
                                            await repo.setGroupMemberMute(
                                              group.groupId,
                                              member.userId,
                                              seconds == 0 ? null : seconds,
                                            );
                                            await reload();
                                          } catch (e) {
                                            if (context.mounted) {
                                              AppToast.error(
                                                context,
                                                context.tr('操作失败'),
                                                detail: e.toString(),
                                              );
                                            }
                                          }
                                        },
                                      ),
                                    if (myRole == 'owner' &&
                                        member.userId != myId &&
                                        member.role != 'owner')
                                      IconButton(
                                        tooltip: member.role == 'admin'
                                            ? context.tr('取消管理员')
                                            : context.tr('设为管理员'),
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
                                                context.tr('设置角色失败'),
                                                detail: e.toString(),
                                              );
                                            }
                                          }
                                        },
                                      ),
                                    if (canRemove)
                                      IconButton(
                                        tooltip: context.tr('移出群聊'),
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
                                                context.tr('移除失败'),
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
                child: Text(context.tr('关闭')),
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
