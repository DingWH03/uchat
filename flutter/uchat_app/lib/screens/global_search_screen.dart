import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../models/social_models.dart';
import '../widgets/app_toast.dart';
import 'chat_screen.dart';

class GlobalSearchScreen extends ConsumerStatefulWidget {
  const GlobalSearchScreen({super.key});

  @override
  ConsumerState<GlobalSearchScreen> createState() => _GlobalSearchScreenState();
}

class _GlobalSearchScreenState extends ConsumerState<GlobalSearchScreen> {
  final _controller = TextEditingController();
  List<GlobalSearchHitItem> _results = [];
  bool _loading = false;
  String? _error;
  String _query = '';

  Future<void> _search() async {
    final query = _query.trim();
    if (query.isEmpty || _loading) return;
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final page = await ref
          .read(chatRepositoryProvider)
          .searchGlobalMessages(query: query, limit: 50);
      if (mounted) {
        setState(() {
          _results = page;
          _loading = false;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _error = e.toString();
          _loading = false;
        });
        AppToast.error(context, context.tr('搜索失败'), detail: e.toString());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('全局搜索'))),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.all(12),
            child: TextField(
              controller: _controller,
              decoration: InputDecoration(
                hintText: context.tr('输入关键字搜索全部会话...'),
                prefixIcon: const Icon(Icons.public),
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(24),
                ),
              ),
              textInputAction: TextInputAction.search,
              onSubmitted: (value) {
                setState(() {
                  _query = value;
                  _results = [];
                });
                _search();
              },
            ),
          ),
          if (_loading) const LinearProgressIndicator(minHeight: 2),
          Expanded(
            child: _error != null
                ? Center(child: Text(_error!))
                : _results.isEmpty && !_loading
                ? Center(child: Text(context.tr('输入关键字开始搜索')))
                : ListView.builder(
                    itemCount: _results.length,
                    itemBuilder: (context, index) {
                      final hit = _results[index];
                      final msg = hit.message;
                      final time = DateFormat('yyyy-MM-dd HH:mm').format(
                        DateTime.fromMillisecondsSinceEpoch(
                          msg.timestamp.toInt(),
                        ),
                      );
                      final title = hit.isGroup
                          ? '群 ${hit.peerId}'
                          : '用户 ${hit.peerId}';
                      return ListTile(
                        leading: Icon(
                          hit.isGroup ? Icons.group : Icons.person,
                        ),
                        title: Text(
                          msg.message,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                        ),
                        subtitle: Text('$title · $time'),
                        onTap: () => Navigator.of(context).push(
                          MaterialPageRoute(
                            builder: (_) => ChatScreen(
                              peerId: hit.peerId,
                              peerName: title,
                              isGroup: hit.isGroup,
                            ),
                          ),
                        ),
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }
}
