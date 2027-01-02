import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../widgets/conversation_tile.dart';
import 'add_friend_screen.dart';
import 'add_group_screen.dart';
import 'chat_screen.dart';
import 'create_group_screen.dart';
import 'search_screen.dart';

class ChatsTab extends ConsumerWidget {
  const ChatsTab({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final conversations = ref.watch(conversationsProvider);

    return Scaffold(
      appBar: AppBar(
        title: Text(context.tr('会话')),
        actions: [
          PopupMenuButton<String>(
            tooltip: context.tr('添加'),
            icon: const Icon(Icons.add),
            onSelected: (value) {
              final route = switch (value) {
                'create_group' => MaterialPageRoute(
                  builder: (_) => const CreateGroupScreen(),
                ),
                'add_friend' => MaterialPageRoute(
                  builder: (_) => const AddFriendScreen(),
                ),
                _ => MaterialPageRoute(builder: (_) => const AddGroupScreen()),
              };
              Navigator.of(context).push(route);
            },
            itemBuilder: (context) => [
              PopupMenuItem(
                value: 'create_group',
                child: ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.group_add_outlined),
                  title: Text(context.tr('发起群聊')),
                ),
              ),
              PopupMenuItem(
                value: 'add_friend',
                child: ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.person_add_alt_1),
                  title: Text(context.tr('添加好友')),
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
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
            child: Material(
              color: Theme.of(context).colorScheme.surfaceContainerHighest,
              borderRadius: BorderRadius.circular(24),
              child: InkWell(
                borderRadius: BorderRadius.circular(24),
                onTap: () => Navigator.of(
                  context,
                ).push(MaterialPageRoute(builder: (_) => const SearchScreen())),
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 16,
                    vertical: 12,
                  ),
                  child: Row(
                    children: [
                      Icon(
                        Icons.search,
                        color: Theme.of(context).colorScheme.onSurfaceVariant,
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Text(
                          context.tr('搜索联系人、群聊、聊天记录'),
                          style: Theme.of(context).textTheme.bodyMedium
                              ?.copyWith(
                                color: Theme.of(
                                  context,
                                ).colorScheme.onSurfaceVariant,
                              ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          Expanded(
            child: conversations.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (e, _) => Center(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    Text(
                      '$e',
                      style: TextStyle(
                        color: Theme.of(context).colorScheme.error,
                      ),
                    ),
                    const SizedBox(height: 16),
                    FilledButton(
                      onPressed: () =>
                          ref.read(conversationsProvider.notifier).refresh(),
                      child: Text(context.tr('重试')),
                    ),
                  ],
                ),
              ),
              data: (items) {
                if (items.isEmpty) {
                  return RefreshIndicator(
                    onRefresh: () =>
                        ref.read(conversationsProvider.notifier).refresh(),
                    child: ListView(
                      physics: const AlwaysScrollableScrollPhysics(),
                      padding: const EdgeInsets.symmetric(
                        horizontal: 24,
                        vertical: 96,
                      ),
                      children: [
                        Icon(
                          Icons.chat_bubble_outline,
                          size: 64,
                          color: Theme.of(context).colorScheme.outline,
                        ),
                        const SizedBox(height: 16),
                        Center(
                          child: Text(
                            context.tr('暂无会话，点击右上角 + 开始聊天'),
                            textAlign: TextAlign.center,
                          ),
                        ),
                        const SizedBox(height: 20),
                        Center(
                          child: FilledButton.tonalIcon(
                            onPressed: () => Navigator.of(context).push(
                              MaterialPageRoute(
                                builder: (_) => const AddFriendScreen(),
                              ),
                            ),
                            icon: const Icon(Icons.person_add_alt_1),
                            label: Text(context.tr('添加好友')),
                          ),
                        ),
                      ],
                    ),
                  );
                }
                return RefreshIndicator(
                  onRefresh: () =>
                      ref.read(conversationsProvider.notifier).refresh(),
                  child: ListView.builder(
                    physics: const AlwaysScrollableScrollPhysics(),
                    itemCount: items.length,
                    itemBuilder: (context, index) {
                      final conv = items[index];
                      return ConversationTile(
                        conversation: conv,
                        onTap: () async {
                          await Navigator.of(context).push(
                            MaterialPageRoute(
                              builder: (_) => ChatScreen(
                                peerId: conv.peerId,
                                peerName: conv.title.isNotEmpty
                                    ? conv.title
                                    : 'ID ${conv.peerId}',
                                isGroup: conv.isGroup,
                                avatarPath: conv.avatarPath,
                              ),
                            ),
                          );
                          ref.invalidate(conversationsProvider);
                        },
                      );
                    },
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
