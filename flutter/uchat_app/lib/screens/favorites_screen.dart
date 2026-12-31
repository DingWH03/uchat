import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../models/social_models.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'chat_screen.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

class FavoritesScreen extends ConsumerStatefulWidget {
  const FavoritesScreen({super.key});

  @override
  ConsumerState<FavoritesScreen> createState() => _FavoritesScreenState();
}

class _FavoritesScreenState extends ConsumerState<FavoritesScreen> {
  List<FavoriteMessageItem> _items = [];
  Map<String, String> _titles = {};
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _loadTitles() async {
    try {
      final contacts = await ref
          .read(chatRepositoryProvider)
          .getContactsLocal();
      final map = <String, String>{};
      for (final f in contacts.friends) {
        map['0:${f.userId}'] = f.username;
      }
      for (final g in contacts.groups) {
        map['1:${g.groupId}'] = g.title;
      }
      if (mounted) setState(() => _titles = map);
    } catch (_) {}
  }

  Future<void> _load() async {
    setState(() => _loading = true);
    await _loadTitles();
    try {
      final list = await ref.read(chatRepositoryProvider).listFavorites();
      if (mounted) setState(() => _items = list);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  String _titleFor(FavoriteMessageItem item) {
    final key = '${item.isGroup ? 1 : 0}:${item.peerId}';
    return _titles[key] ?? 'ID ${item.peerId}';
  }

  Future<void> _remove(FavoriteMessageItem item) async {
    try {
      await ref
          .read(chatRepositoryProvider)
          .setMessageFavorite(item.message.messageId, item.isGroup, false);
      if (mounted) setState(() => _items.remove(item));
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('收藏夹'))),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : _items.isEmpty
          ? Center(child: Text(context.tr('暂无收藏')))
          : ListView.builder(
              itemCount: _items.length,
              itemBuilder: (context, index) {
                final item = _items[index];
                final msg = item.message;
                final time = DateFormat('yyyy-MM-dd HH:mm').format(
                  DateTime.fromMillisecondsSinceEpoch(msg.timestamp.toInt()),
                );
                return ListTile(
                  leading: AvatarWidget(label: _titleFor(item)),
                  title: Text(
                    msg.message,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                  subtitle: Text('${_titleFor(item)} · $time'),
                  trailing: IconButton(
                    tooltip: context.tr('取消收藏'),
                    icon: const Icon(Icons.bookmark_remove_outlined),
                    onPressed: () => _remove(item),
                  ),
                  onTap: () async {
                    await Navigator.of(context).push(
                      MaterialPageRoute(
                        builder: (_) => ChatScreen(
                          peerId: item.peerId,
                          peerName: _titleFor(item),
                          isGroup: item.isGroup,
                        ),
                      ),
                    );
                    await _load();
                  },
                );
              },
            ),
    );
  }
}
