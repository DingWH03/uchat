import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'chat_screen.dart';
import 'friend_profile_screen.dart';
import 'group_files_screen.dart';
import 'group_join_requests_screen.dart';
import 'group_members_screen.dart';

class GroupInfoScreen extends ConsumerStatefulWidget {
  final int groupId;
  final String groupName;

  const GroupInfoScreen({
    super.key,
    required this.groupId,
    required this.groupName,
  });

  @override
  ConsumerState<GroupInfoScreen> createState() => _GroupInfoScreenState();
}

class _GroupInfoScreenState extends ConsumerState<GroupInfoScreen> {
  GroupInfoItem? _info;
  List<GroupMemberItem> _members = [];
  int? _myId;
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = _info == null;
      _error = null;
    });
    try {
      final repo = ref.read(chatRepositoryProvider);
      final info = await repo.getGroupInfo(widget.groupId);
      final members = await repo.getGroupMembersDetail(widget.groupId);
      final state = await repo.getStateSnapshot();
      if (!mounted) return;
      setState(() {
        _info = info;
        _members = members;
        _myId = state.userId;
        _loading = false;
      });
    } catch (e) {
      if (mounted) {
        setState(() {
          _error = e.toString();
          _loading = false;
        });
      }
    }
  }

  String _myRole() {
    final myId = _myId;
    if (myId == null) return 'member';
    for (final member in _members) {
      if (member.userId == myId) return member.role;
    }
    return 'member';
  }

  Future<void> _editName() async {
    final controller = TextEditingController(
      text: _info?.title ?? widget.groupName,
    );
    final title = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('修改群名称')),
        content: TextField(
          controller: controller,
          decoration: InputDecoration(labelText: context.tr('群名称')),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text.trim()),
            child: Text(context.tr('保存')),
          ),
        ],
      ),
    );
    if (title == null || title.isEmpty || title == _info?.title) return;
    try {
      await ref.read(chatRepositoryProvider).renameGroup(widget.groupId, title);
      ref.invalidate(contactsProvider);
      ref.invalidate(conversationsProvider);
      await _load();
      if (mounted) AppToast.success(context, context.tr('群聊资料已更新'));
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('修改失败'), detail: e.toString());
      }
    }
  }

  Future<void> _editAnnouncement() async {
    final controller = TextEditingController(text: _info?.announcement ?? '');
    final value = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('修改群公告')),
        content: TextField(
          controller: controller,
          maxLines: 4,
          maxLength: 500,
          decoration: InputDecoration(hintText: context.tr('输入群公告')),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text.trim()),
            child: Text(context.tr('保存')),
          ),
        ],
      ),
    );
    if (value == null) return;
    try {
      await ref
          .read(chatRepositoryProvider)
          .updateGroupAnnouncement(widget.groupId, value);
      await _load();
      if (mounted) AppToast.success(context, context.tr('群聊资料已更新'));
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('修改失败'), detail: e.toString());
      }
    }
  }

  Future<void> _toggleMuteAll(bool value) async {
    try {
      await ref
          .read(chatRepositoryProvider)
          .setGroupMuteAll(widget.groupId, value);
      await _load();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final info = _info;
    final myRole = _myRole();
    final isManager = myRole == 'owner' || myRole == 'admin';
    final title = info?.title ?? widget.groupName;
    final memberCount = (info != null && info.memberCount > 0)
        ? info.memberCount
        : _members.length;
    final roleLabel = switch (myRole) {
      'owner' => context.tr('群主'),
      'admin' => context.tr('管理员'),
      _ => context.tr('成员'),
    };

    return Scaffold(
      appBar: AppBar(title: Text(context.tr('群聊资料'))),
      body: _loading && info == null
          ? const Center(child: CircularProgressIndicator())
          : _error != null && info == null
          ? Center(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Text(_error!, textAlign: TextAlign.center),
                  const SizedBox(height: 12),
                  FilledButton(onPressed: _load, child: Text(context.tr('重试'))),
                ],
              ),
            )
          : RefreshIndicator(
              onRefresh: _load,
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  Center(child: AvatarWidget(label: title, radius: 40)),
                  const SizedBox(height: 12),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Flexible(
                        child: Text(
                          title,
                          style: Theme.of(context).textTheme.titleLarge,
                          textAlign: TextAlign.center,
                        ),
                      ),
                      if (isManager)
                        IconButton(
                          tooltip: context.tr('修改群名称'),
                          icon: const Icon(Icons.edit_outlined, size: 20),
                          onPressed: _editName,
                        ),
                    ],
                  ),
                  Text(
                    '${context.tr('群号')}: ${widget.groupId} · '
                    '${context.tr('群成员人数')}: $memberCount',
                    textAlign: TextAlign.center,
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  const SizedBox(height: 8),
                  Center(
                    child: Chip(
                      avatar: const Icon(Icons.person_outline, size: 16),
                      label: Text('${context.tr('我的角色')}: $roleLabel'),
                      visualDensity: VisualDensity.compact,
                    ),
                  ),
                  const SizedBox(height: 16),
                  FilledButton.icon(
                    onPressed: () => Navigator.of(context).push(
                      MaterialPageRoute(
                        builder: (_) => ChatScreen(
                          peerId: widget.groupId,
                          peerName: title,
                          isGroup: true,
                        ),
                      ),
                    ),
                    icon: const Icon(Icons.chat_bubble_outline),
                    label: Text(context.tr('发送消息')),
                  ),
                  const SizedBox(height: 16),
                  Card(
                    child: Column(
                      children: [
                        ListTile(
                          leading: const Icon(Icons.campaign_outlined),
                          title: Text(context.tr('群公告')),
                          trailing: isManager
                              ? IconButton(
                                  tooltip: context.tr('修改群公告'),
                                  icon: const Icon(
                                    Icons.edit_outlined,
                                    size: 20,
                                  ),
                                  onPressed: _editAnnouncement,
                                )
                              : null,
                        ),
                        Padding(
                          padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                          child: Align(
                            alignment: Alignment.centerLeft,
                            child: Text(
                              (info?.announcement.trim().isNotEmpty ?? false)
                                  ? info!.announcement.trim()
                                  : context.tr('暂无群公告'),
                              style: Theme.of(context).textTheme.bodyMedium,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 12),
                  Card(
                    child: Column(
                      children: [
                        ListTile(
                          leading: const Icon(Icons.people_outline),
                          title: Text(context.tr('群成员')),
                          subtitle: Text('$memberCount'),
                          trailing: TextButton(
                            onPressed: () async {
                              await Navigator.of(context).push(
                                MaterialPageRoute(
                                  builder: (_) => GroupMembersScreen(
                                    groupId: widget.groupId,
                                    groupName: title,
                                  ),
                                ),
                              );
                              if (mounted) _load();
                            },
                            child: Text(context.tr('查看全部')),
                          ),
                        ),
                        if (_members.isNotEmpty) ...[
                          const Divider(height: 1),
                          SizedBox(
                            height: 104,
                            child: ListView.builder(
                              scrollDirection: Axis.horizontal,
                              padding: const EdgeInsets.symmetric(
                                horizontal: 12,
                                vertical: 8,
                              ),
                              itemCount: _members.length,
                              itemBuilder: (context, index) {
                                final member = _members[index];
                                return InkWell(
                                  borderRadius: BorderRadius.circular(8),
                                  onTap: () => Navigator.of(context).push(
                                    MaterialPageRoute(
                                      builder: (_) => FriendProfileScreen(
                                        userId: member.userId,
                                        initialUsername: member.username,
                                        assumeFriend: false,
                                      ),
                                    ),
                                  ),
                                  child: SizedBox(
                                    width: 72,
                                    child: Column(
                                      children: [
                                        AvatarWidget(
                                          label: member.username,
                                          radius: 20,
                                        ),
                                        const SizedBox(height: 4),
                                        Text(
                                          member.username,
                                          maxLines: 1,
                                          overflow: TextOverflow.ellipsis,
                                          style: Theme.of(
                                            context,
                                          ).textTheme.bodySmall,
                                        ),
                                      ],
                                    ),
                                  ),
                                );
                              },
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(height: 12),
                  Card(
                    child: Column(
                      children: [
                        if (isManager) ...[
                          ListTile(
                            leading: const Icon(Icons.how_to_reg_outlined),
                            title: Text(context.tr('入群申请')),
                            subtitle: Text(context.tr('审批申请加入的用户')),
                            trailing: const Icon(Icons.chevron_right),
                            onTap: () async {
                              await Navigator.of(context).push(
                                MaterialPageRoute(
                                  builder: (_) => GroupJoinRequestsScreen(
                                    groupId: widget.groupId,
                                    groupName: title,
                                  ),
                                ),
                              );
                              if (mounted) _load();
                            },
                          ),
                          const Divider(height: 1),
                          SwitchListTile(
                            secondary: const Icon(Icons.volume_off_outlined),
                            title: Text(context.tr('全员禁言')),
                            value: info?.muteAll ?? false,
                            onChanged: _toggleMuteAll,
                          ),
                          const Divider(height: 1),
                        ],
                        ListTile(
                          leading: const Icon(Icons.folder_outlined),
                          title: Text(context.tr('群文件')),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: () => Navigator.of(context).push(
                            MaterialPageRoute(
                              builder: (_) => GroupFilesScreen(
                                groupId: widget.groupId,
                                groupName: title,
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
    );
  }
}
