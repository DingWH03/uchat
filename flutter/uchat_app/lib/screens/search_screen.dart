import 'dart:async';

import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/avatar_widget.dart';
import 'add_friend_screen.dart';
import 'add_group_screen.dart';
import 'chat_screen.dart';
import 'friend_profile_screen.dart';
import 'group_info_screen.dart';

enum _SearchCategory { all, contacts, groups, messages }

class SearchScreen extends ConsumerStatefulWidget {
  const SearchScreen({super.key});

  @override
  ConsumerState<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends ConsumerState<SearchScreen> {
  final _controller = TextEditingController();
  Timer? _debounce;
  int _requestSeq = 0;
  _SearchCategory _category = _SearchCategory.all;
  List<GlobalSearchHitItem> _messageHits = [];
  bool _loadingMessages = false;
  bool _usingLocalFallback = false;
  String? _messageError;

  @override
  void dispose() {
    _debounce?.cancel();
    _controller.dispose();
    super.dispose();
  }

  void _onQueryChanged(String value) {
    _debounce?.cancel();
    _requestSeq++;
    setState(() {
      _messageHits = [];
      _messageError = null;
      _usingLocalFallback = false;
      _loadingMessages = false;
    });
    if (value.trim().isEmpty) return;
    _debounce = Timer(
      const Duration(milliseconds: 320),
      () => _searchMessages(value.trim()),
    );
  }

  Future<void> _searchMessages(String query) async {
    if (query.isEmpty) return;
    final seq = ++_requestSeq;
    setState(() {
      _loadingMessages = true;
      _messageError = null;
    });
    try {
      final repo = ref.read(chatRepositoryProvider);
      List<GlobalSearchHitItem> hits;
      var fallback = false;
      try {
        hits = await repo.searchGlobalMessages(query: query, limit: 50);
      } catch (_) {
        fallback = true;
        final local = await repo.searchMessages(query: query, limit: 50);
        hits = local
            .map(
              (s) => GlobalSearchHitItem(
                peerId: s.peerId,
                isGroup: s.isGroup,
                message: ChatMessageDto(
                  messageId: s.messageId,
                  senderId: s.senderId,
                  message: s.message,
                  timestamp: s.timestamp,
                  messageType: s.messageType,
                  replyToMessageId: s.replyToMessageId,
                  mentions: s.mentions,
                ),
              ),
            )
            .toList();
      }
      if (!mounted || seq != _requestSeq) return;
      if (_controller.text.trim() != query) return;
      setState(() {
        _messageHits = hits;
        _loadingMessages = false;
        _usingLocalFallback = fallback;
      });
    } catch (e) {
      if (!mounted || seq != _requestSeq) return;
      setState(() {
        _loadingMessages = false;
        _messageHits = [];
        _messageError = e.toString();
      });
    }
  }

  String _peerTitle(
    GlobalSearchHitItem hit,
    Map<int, FriendDto> friendMap,
    Map<int, GroupDto> groupMap,
  ) {
    if (hit.isGroup) {
      return groupMap[hit.peerId]?.title ?? '${context.tr('群聊')} ${hit.peerId}';
    }
    return friendMap[hit.peerId]?.username ??
        '${context.tr('用户')} ${hit.peerId}';
  }

  Widget _sectionTitle(BuildContext context, String title) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 16, 16, 4),
      child: Text(
        title,
        style: Theme.of(context).textTheme.titleSmall?.copyWith(
          color: Theme.of(context).colorScheme.primary,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final query = _controller.text.trim();
    final q = query.toLowerCase();
    final contacts = ref.watch(contactsProvider).asData?.value;
    final friends = contacts?.friends ?? const <FriendDto>[];
    final groups = contacts?.groups ?? const <GroupDto>[];
    final friendMap = {for (final f in friends) f.userId: f};
    final groupMap = {for (final g in groups) g.groupId: g};

    final matchedFriends = q.isEmpty
        ? const <FriendDto>[]
        : friends
              .where(
                (f) =>
                    f.username.toLowerCase().contains(q) ||
                    f.userId.toString().contains(q),
              )
              .toList();
    final matchedGroups = q.isEmpty
        ? const <GroupDto>[]
        : groups
              .where(
                (g) =>
                    g.title.toLowerCase().contains(q) ||
                    g.groupId.toString().contains(q),
              )
              .toList();

    final showContacts =
        _category == _SearchCategory.all ||
        _category == _SearchCategory.contacts;
    final showGroups =
        _category == _SearchCategory.all || _category == _SearchCategory.groups;
    final showMessages =
        _category == _SearchCategory.all ||
        _category == _SearchCategory.messages;

    final children = <Widget>[];
    if (showContacts && matchedFriends.isNotEmpty) {
      children.add(_sectionTitle(context, context.tr('联系人')));
      for (final friend in matchedFriends) {
        children.add(
          ListTile(
            leading: AvatarWidget(label: friend.username),
            title: Text(friend.username),
            subtitle: Text('ID: ${friend.userId}'),
            onTap: () => Navigator.of(context).push(
              MaterialPageRoute(
                builder: (_) => FriendProfileScreen(
                  userId: friend.userId,
                  initialUsername: friend.username,
                ),
              ),
            ),
          ),
        );
      }
    }
    if (showGroups && matchedGroups.isNotEmpty) {
      children.add(_sectionTitle(context, context.tr('群聊')));
      for (final group in matchedGroups) {
        children.add(
          ListTile(
            leading: AvatarWidget(label: group.title),
            title: Text(group.title),
            subtitle: Text('${context.tr('群号')}: ${group.groupId}'),
            onTap: () => Navigator.of(context).push(
              MaterialPageRoute(
                builder: (_) => GroupInfoScreen(
                  groupId: group.groupId,
                  groupName: group.title,
                ),
              ),
            ),
          ),
        );
      }
    }
    if (showMessages && query.isNotEmpty) {
      if (_usingLocalFallback) {
        children.add(
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
            child: Text(
              context.tr('离线模式，仅显示本地搜索结果'),
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
        );
      }
      if (_messageError != null) {
        children.add(
          Padding(
            padding: const EdgeInsets.all(16),
            child: Text(
              _messageError!,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ),
        );
      }
      if (_messageHits.isNotEmpty) {
        children.add(_sectionTitle(context, context.tr('消息记录')));
        for (final hit in _messageHits) {
          final title = _peerTitle(hit, friendMap, groupMap);
          final msg = hit.message;
          final time = DateFormat(
            'MM-dd HH:mm',
          ).format(DateTime.fromMillisecondsSinceEpoch(msg.timestamp.toInt()));
          children.add(
            ListTile(
              leading: AvatarWidget(label: title),
              title: Text(title),
              subtitle: Text(
                msg.message,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
              ),
              trailing: Text(
                time,
                style: Theme.of(context).textTheme.bodySmall,
              ),
              onTap: () => Navigator.of(context).push(
                MaterialPageRoute(
                  builder: (_) => ChatScreen(
                    peerId: hit.peerId,
                    peerName: title,
                    isGroup: hit.isGroup,
                  ),
                ),
              ),
            ),
          );
        }
      }
    }

    final hasResult = children.isNotEmpty;
    final loading = _loadingMessages && query.isNotEmpty;
    final numericId = int.tryParse(query);

    return Scaffold(
      appBar: AppBar(title: Text(context.tr('搜索'))),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
            child: TextField(
              controller: _controller,
              autofocus: true,
              textInputAction: TextInputAction.search,
              onChanged: _onQueryChanged,
              onSubmitted: (value) {
                _debounce?.cancel();
                _searchMessages(value.trim());
              },
              decoration: InputDecoration(
                hintText: context.tr('搜索联系人、群聊、聊天记录'),
                prefixIcon: const Icon(Icons.search),
                suffixIcon: query.isEmpty
                    ? null
                    : IconButton(
                        tooltip: context.tr('清除'),
                        icon: const Icon(Icons.clear),
                        onPressed: () {
                          _controller.clear();
                          _onQueryChanged('');
                        },
                      ),
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(24),
                ),
              ),
            ),
          ),
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: Row(
              children: [
                for (final entry in [
                  (_SearchCategory.all, context.tr('全部')),
                  (_SearchCategory.contacts, context.tr('联系人')),
                  (_SearchCategory.groups, context.tr('群聊')),
                  (_SearchCategory.messages, context.tr('消息记录')),
                ]) ...[
                  ChoiceChip(
                    label: Text(entry.$2),
                    selected: _category == entry.$1,
                    onSelected: (_) => setState(() => _category = entry.$1),
                  ),
                  const SizedBox(width: 8),
                ],
              ],
            ),
          ),
          if (loading) const LinearProgressIndicator(minHeight: 2),
          Expanded(
            child: query.isEmpty
                ? Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(
                          Icons.manage_search,
                          size: 64,
                          color: Theme.of(context).colorScheme.outline,
                        ),
                        const SizedBox(height: 12),
                        Text(context.tr('输入关键字开始搜索')),
                      ],
                    ),
                  )
                : RefreshIndicator(
                    onRefresh: () => _searchMessages(query),
                    child: ListView(
                      physics: const AlwaysScrollableScrollPhysics(),
                      children: [
                        if (loading && !hasResult)
                          const Padding(
                            padding: EdgeInsets.symmetric(vertical: 48),
                            child: Center(child: CircularProgressIndicator()),
                          ),
                        ...children,
                        if (!loading && !hasResult)
                          Padding(
                            padding: const EdgeInsets.fromLTRB(24, 48, 24, 16),
                            child: Column(
                              children: [
                                Icon(
                                  Icons.search_off,
                                  size: 56,
                                  color: Theme.of(context).colorScheme.outline,
                                ),
                                const SizedBox(height: 12),
                                Text(context.tr('未找到相关结果')),
                              ],
                            ),
                          ),
                        if (numericId != null && !loading) ...[
                          const Divider(),
                          ListTile(
                            leading: const Icon(Icons.person_search_outlined),
                            title: Text(context.tr('按用户 ID 添加好友')),
                            subtitle: Text('ID: $numericId'),
                            trailing: const Icon(Icons.chevron_right),
                            onTap: () => Navigator.of(context).push(
                              MaterialPageRoute(
                                builder: (_) => AddFriendScreen(
                                  initialUserId: '$numericId',
                                ),
                              ),
                            ),
                          ),
                          ListTile(
                            leading: const Icon(Icons.group_add_outlined),
                            title: Text(context.tr('按群号加入群聊')),
                            subtitle: Text('${context.tr('群号')}: $numericId'),
                            trailing: const Icon(Icons.chevron_right),
                            onTap: () => Navigator.of(context).push(
                              MaterialPageRoute(
                                builder: (_) => AddGroupScreen(
                                  initialGroupId: '$numericId',
                                ),
                              ),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}
