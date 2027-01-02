import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'friend_profile_screen.dart';

class GroupMembersScreen extends ConsumerStatefulWidget {
  final int groupId;
  final String groupName;

  const GroupMembersScreen({
    super.key,
    required this.groupId,
    required this.groupName,
  });

  @override
  ConsumerState<GroupMembersScreen> createState() => _GroupMembersScreenState();
}

class _GroupMembersScreenState extends ConsumerState<GroupMembersScreen> {
  List<GroupMemberItem> _members = [];
  int? _myId;
  bool _loading = true;
  String _filter = '';

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final repo = ref.read(chatRepositoryProvider);
      final members = await repo.getGroupMembersDetail(widget.groupId);
      final state = await repo.getStateSnapshot();
      if (mounted) {
        setState(() {
          _members = members;
          _myId = state.userId;
          _loading = false;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() => _loading = false);
        AppToast.error(context, context.tr('加载群成员失败'), detail: e.toString());
      }
    }
  }

  String _myRole() {
    final myId = _myId;
    if (myId == null) return 'member';
    for (final m in _members) {
      if (m.userId == myId) return m.role;
    }
    return 'member';
  }

  String _roleLabel(BuildContext context, String role) => switch (role) {
    'owner' => context.tr('群主'),
    'admin' => context.tr('管理员'),
    _ => context.tr('成员'),
  };

  Future<void> _showMuteMenu(GroupMemberItem member) async {
    final selected = await showModalBottomSheet<int>(
      context: context,
      builder: (context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (member.isMuted)
              ListTile(
                leading: const Icon(Icons.volume_up),
                title: Text(context.tr('解除禁言')),
                onTap: () => Navigator.pop(context, 0),
              ),
            for (final entry in const [
              ('1小时', 3600),
              ('24小时', 86400),
              ('7天', 604800),
            ])
              ListTile(
                leading: const Icon(Icons.timer_outlined),
                title: Text(context.tr(entry.$1)),
                onTap: () => Navigator.pop(context, entry.$2),
              ),
          ],
        ),
      ),
    );
    if (selected == null) return;
    try {
      await ref
          .read(chatRepositoryProvider)
          .setGroupMemberMute(
            widget.groupId,
            member.userId,
            selected == 0 ? null : selected,
          );
      await _load();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  Future<void> _toggleRole(GroupMemberItem member) async {
    try {
      await ref
          .read(chatRepositoryProvider)
          .setGroupRole(
            widget.groupId,
            member.userId,
            member.role == 'admin' ? 'member' : 'admin',
          );
      await _load();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('设置角色失败'), detail: e.toString());
      }
    }
  }

  Future<void> _removeMember(GroupMemberItem member) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('确认移出群成员')),
        content: Text('${context.tr('移出群聊')} ${member.username}？'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(context.tr('确定')),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await ref
          .read(chatRepositoryProvider)
          .removeGroupMember(widget.groupId, member.userId);
      await _load();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('移除失败'), detail: e.toString());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final myRole = _myRole();
    final isManager = myRole == 'owner' || myRole == 'admin';
    final q = _filter.trim().toLowerCase();
    final filtered = q.isEmpty
        ? _members
        : _members
              .where(
                (m) =>
                    m.username.toLowerCase().contains(q) ||
                    m.userId.toString().contains(q),
              )
              .toList();

    return Scaffold(
      appBar: AppBar(title: Text('${context.tr('群成员')} · ${widget.groupName}')),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
            child: TextField(
              decoration: InputDecoration(
                hintText: context.tr('搜索群成员'),
                prefixIcon: const Icon(Icons.search),
                isDense: true,
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(24),
                ),
              ),
              onChanged: (value) => setState(() => _filter = value),
            ),
          ),
          if (_loading) const LinearProgressIndicator(minHeight: 2),
          Expanded(
            child: filtered.isEmpty
                ? Center(child: Text(context.tr(_loading ? '加载中…' : '暂无成员')))
                : RefreshIndicator(
                    onRefresh: _load,
                    child: ListView.builder(
                      physics: const AlwaysScrollableScrollPhysics(),
                      itemCount: filtered.length,
                      itemBuilder: (context, index) {
                        final member = filtered[index];
                        final isSelf = member.userId == _myId;
                        final canMute =
                            isManager &&
                            !isSelf &&
                            member.role != 'owner' &&
                            !(myRole == 'admin' && member.role == 'admin');
                        final canSetRole = myRole == 'owner' && !isSelf;
                        final canRemove =
                            !isSelf &&
                            member.role != 'owner' &&
                            (myRole == 'owner' ||
                                (myRole == 'admin' && member.role == 'member'));
                        final hasActions = canMute || canSetRole || canRemove;
                        return ListTile(
                          leading: AvatarWidget(label: member.username),
                          title: Row(
                            children: [
                              Flexible(
                                child: Text(
                                  member.username,
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                              if (isSelf) ...[
                                const SizedBox(width: 6),
                                Text(
                                  '(${context.tr('我')})',
                                  style: Theme.of(context).textTheme.bodySmall,
                                ),
                              ],
                            ],
                          ),
                          subtitle: Text(
                            'ID: ${member.userId} · '
                            '${_roleLabel(context, member.role)}'
                            '${member.isMuted ? ' · ${context.tr('禁言')}' : ''}',
                          ),
                          onTap: () => Navigator.of(context).push(
                            MaterialPageRoute(
                              builder: (_) => FriendProfileScreen(
                                userId: member.userId,
                                initialUsername: member.username,
                                assumeFriend: false,
                              ),
                            ),
                          ),
                          trailing: hasActions
                              ? PopupMenuButton<String>(
                                  onSelected: (action) {
                                    switch (action) {
                                      case 'mute':
                                        _showMuteMenu(member);
                                      case 'role':
                                        _toggleRole(member);
                                      case 'remove':
                                        _removeMember(member);
                                    }
                                  },
                                  itemBuilder: (context) => [
                                    if (canMute)
                                      PopupMenuItem(
                                        value: 'mute',
                                        child: Text(
                                          context.tr(
                                            member.isMuted ? '解除禁言' : '禁言',
                                          ),
                                        ),
                                      ),
                                    if (canSetRole)
                                      PopupMenuItem(
                                        value: 'role',
                                        child: Text(
                                          context.tr(
                                            member.role == 'admin'
                                                ? '取消管理员'
                                                : '设为管理员',
                                          ),
                                        ),
                                      ),
                                    if (canRemove)
                                      PopupMenuItem(
                                        value: 'remove',
                                        child: Text(context.tr('移出群聊')),
                                      ),
                                  ],
                                )
                              : const Icon(Icons.chevron_right),
                        );
                      },
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}
