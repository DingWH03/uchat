import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'add_friend_screen.dart';

class FriendRequestsScreen extends ConsumerStatefulWidget {
  const FriendRequestsScreen({super.key});

  @override
  ConsumerState<FriendRequestsScreen> createState() =>
      _FriendRequestsScreenState();
}

class _FriendRequestsScreenState extends ConsumerState<FriendRequestsScreen> {
  int _filter = 0;

  Future<void> _handleRequest(
    FriendRequestRecordItem request, {
    required bool accept,
  }) async {
    try {
      final repo = ref.read(chatRepositoryProvider);
      if (accept) {
        await repo.acceptFriendRequest(request.userId);
      } else {
        await repo.rejectFriendRequest(request.userId);
      }
      ref.invalidate(contactsProvider);
      await ref.read(friendRequestsProvider.notifier).refresh();
      if (mounted) {
        AppToast.success(
          context,
          accept ? context.tr('已同意好友申请') : context.tr('已拒绝好友申请'),
        );
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  String _formatTime(int ts) {
    if (ts <= 0) return '';
    return DateFormat(
      'yyyy-MM-dd HH:mm',
    ).format(DateTime.fromMillisecondsSinceEpoch(ts));
  }

  Widget _sectionHeader(BuildContext context, String title, int count) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 16, 16, 4),
      child: Text(
        '$title ($count)',
        style: Theme.of(context).textTheme.titleSmall?.copyWith(
          color: Theme.of(context).colorScheme.primary,
        ),
      ),
    );
  }

  Widget _incomingTile(FriendRequestRecordItem request) {
    final time = _formatTime(request.createdAt);
    return ListTile(
      leading: AvatarWidget(label: request.username),
      title: Text(request.username),
      subtitle: Text(
        time.isEmpty
            ? 'ID: ${request.userId}'
            : 'ID: ${request.userId} · $time',
      ),
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          IconButton(
            tooltip: context.tr('拒绝'),
            icon: const Icon(Icons.close),
            onPressed: () => _handleRequest(request, accept: false),
          ),
          IconButton.filledTonal(
            tooltip: context.tr('同意'),
            icon: const Icon(Icons.check),
            onPressed: () => _handleRequest(request, accept: true),
          ),
        ],
      ),
    );
  }

  Widget _outgoingTile(FriendRequestRecordItem request) {
    final time = _formatTime(request.createdAt);
    return ListTile(
      leading: AvatarWidget(label: request.username),
      title: Text(request.username),
      subtitle: Text(
        time.isEmpty
            ? 'ID: ${request.userId}'
            : 'ID: ${request.userId} · $time',
      ),
      trailing: Chip(
        label: Text(context.tr('等待验证')),
        visualDensity: VisualDensity.compact,
      ),
    );
  }

  Widget _historyTile(FriendRequestRecordItem request) {
    final accepted = request.isAccepted;
    final time = _formatTime(request.handledAt ?? request.createdAt);
    final direction = context.tr(request.isIncoming ? '收到' : '发出');
    final statusText = accepted ? context.tr('已同意') : context.tr('已拒绝');
    final scheme = Theme.of(context).colorScheme;
    return ListTile(
      leading: AvatarWidget(label: request.username),
      title: Text(request.username),
      subtitle: Text(
        'ID: ${request.userId} · $direction'
        '${time.isEmpty ? '' : ' · $time'}',
      ),
      trailing: Chip(
        avatar: Icon(
          accepted ? Icons.check_circle : Icons.cancel,
          size: 16,
          color: accepted ? scheme.primary : scheme.error,
        ),
        label: Text(statusText),
        visualDensity: VisualDensity.compact,
      ),
    );
  }

  Widget _emptyState(BuildContext context) {
    return ListView(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 80),
      children: [
        Icon(
          Icons.people_outline,
          size: 64,
          color: Theme.of(context).colorScheme.outline,
        ),
        const SizedBox(height: 16),
        Center(
          child: Text(
            context.tr('暂无好友申请'),
            style: Theme.of(context).textTheme.titleMedium,
          ),
        ),
        const SizedBox(height: 8),
        Center(
          child: Text(
            context.tr('通过用户 ID 查找并发送好友申请'),
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodyMedium,
          ),
        ),
        const SizedBox(height: 20),
        Center(
          child: FilledButton.icon(
            onPressed: () => Navigator.of(
              context,
            ).push(MaterialPageRoute(builder: (_) => const AddFriendScreen())),
            icon: const Icon(Icons.person_add_alt_1),
            label: Text(context.tr('添加好友')),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final overviewAsync = ref.watch(friendRequestsProvider);
    return Scaffold(
      appBar: AppBar(
        title: Text(context.tr('新的朋友')),
        actions: [
          IconButton(
            tooltip: context.tr('添加好友'),
            icon: const Icon(Icons.person_add_alt_1),
            onPressed: () => Navigator.of(
              context,
            ).push(MaterialPageRoute(builder: (_) => const AddFriendScreen())),
          ),
        ],
      ),
      body: overviewAsync.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Text('$e'),
              const SizedBox(height: 12),
              FilledButton(
                onPressed: () => ref.invalidate(friendRequestsProvider),
                child: Text(context.tr('重试')),
              ),
            ],
          ),
        ),
        data: (overview) {
          if (overview.isEmpty) return _emptyState(context);
          final filters = [
            context.tr('全部'),
            '${context.tr('好友申请')} (${overview.incoming.length})',
            '${context.tr('我发出的')} (${overview.outgoing.length})',
            '${context.tr('历史记录')} (${overview.history.length})',
          ];
          final children = <Widget>[];
          if (_filter == 0 || _filter == 1) {
            if (overview.incoming.isNotEmpty) {
              children.add(
                _sectionHeader(
                  context,
                  context.tr('待处理'),
                  overview.incoming.length,
                ),
              );
              children.addAll(overview.incoming.map(_incomingTile));
            } else if (_filter == 1) {
              children.add(
                Padding(
                  padding: const EdgeInsets.all(32),
                  child: Center(child: Text(context.tr('暂无待处理的好友申请'))),
                ),
              );
            }
          }
          if (_filter == 0 || _filter == 2) {
            if (overview.outgoing.isNotEmpty) {
              children.add(
                _sectionHeader(
                  context,
                  context.tr('我发出的'),
                  overview.outgoing.length,
                ),
              );
              children.addAll(overview.outgoing.map(_outgoingTile));
            } else if (_filter == 2) {
              children.add(
                Padding(
                  padding: const EdgeInsets.all(32),
                  child: Center(child: Text(context.tr('暂无数据'))),
                ),
              );
            }
          }
          if (_filter == 0 || _filter == 3) {
            if (overview.history.isNotEmpty) {
              children.add(
                _sectionHeader(
                  context,
                  context.tr('历史记录'),
                  overview.history.length,
                ),
              );
              children.addAll(overview.history.map(_historyTile));
            } else if (_filter == 3) {
              children.add(
                Padding(
                  padding: const EdgeInsets.all(32),
                  child: Center(child: Text(context.tr('暂无数据'))),
                ),
              );
            }
          }
          return Column(
            children: [
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                padding: const EdgeInsets.fromLTRB(12, 10, 12, 4),
                child: Row(
                  children: [
                    for (var i = 0; i < filters.length; i++) ...[
                      ChoiceChip(
                        label: Text(filters[i]),
                        selected: _filter == i,
                        onSelected: (_) => setState(() => _filter = i),
                      ),
                      const SizedBox(width: 8),
                    ],
                  ],
                ),
              ),
              Expanded(
                child: RefreshIndicator(
                  onRefresh: () =>
                      ref.read(friendRequestsProvider.notifier).refresh(),
                  child: ListView(
                    physics: const AlwaysScrollableScrollPhysics(),
                    children: children,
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
