import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../widgets/conversation_tile.dart';
import 'chat_screen.dart';
import 'search_screen.dart';
import 'favorites_screen.dart';
import 'global_search_screen.dart';

class ChatsTab extends ConsumerWidget {
  const ChatsTab({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final conversations = ref.watch(conversationsProvider);

    return Scaffold(
      appBar: AppBar(
        title: Text(context.tr('会话')),
        actions: [
          IconButton(
            icon: const Icon(Icons.search),
            onPressed: () => Navigator.of(
              context,
            ).push(MaterialPageRoute(builder: (_) => const SearchScreen())),
            tooltip: context.tr('搜索消息'),
          ),
          IconButton(
            icon: const Icon(Icons.public),
            onPressed: () => Navigator.of(
              context,
            ).push(MaterialPageRoute(builder: (_) => const GlobalSearchScreen())),
            tooltip: context.tr('全局搜索'),
          ),
          IconButton(
            icon: const Icon(Icons.bookmarks_outlined),
            onPressed: () => Navigator.of(
              context,
            ).push(MaterialPageRoute(builder: (_) => const FavoritesScreen())),
            tooltip: context.tr('收藏夹'),
          ),
          IconButton(
            icon: const Icon(Icons.sync),
            onPressed: () => ref.read(conversationsProvider.notifier).refresh(),
            tooltip: context.tr('同步'),
          ),
        ],
      ),
      body: conversations.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Text(
                '$e',
                style: TextStyle(color: Theme.of(context).colorScheme.error),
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
            return Center(child: Text(context.tr('暂无会话，去通讯录开始聊天吧')));
          }
          return RefreshIndicator(
            onRefresh: () => ref.read(conversationsProvider.notifier).refresh(),
            child: ListView.builder(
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
    );
  }
}
