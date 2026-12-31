import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../src/rust/api/api.dart';
import '../widgets/avatar_widget.dart';
import 'chat_screen.dart';

class SearchScreen extends ConsumerStatefulWidget {
  const SearchScreen({super.key});

  @override
  ConsumerState<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends ConsumerState<SearchScreen> {
  final _controller = TextEditingController();
  final _scrollController = ScrollController();
  List<SearchMessageDto> _results = [];
  Map<String, String> _titles = {};
  bool _loading = false;
  bool _loadingMore = false;
  bool _hasMore = true;
  String? _error;
  String _query = '';

  @override
  void initState() {
    super.initState();
    _scrollController.addListener(_onScroll);
    _loadTitles();
  }

  Future<void> _loadTitles() async {
    try {
      final contacts = await ref
          .read(chatRepositoryProvider)
          .getContactsLocal();
      final map = <String, String>{};
      for (final friend in contacts.friends) {
        map['0:${friend.userId}'] = friend.username;
      }
      for (final group in contacts.groups) {
        map['1:${group.groupId}'] = group.title;
      }
      if (mounted) setState(() => _titles = map);
    } catch (_) {
      // 标题缺失时退回显示 ID。
    }
  }

  void _onScroll() {
    if (_scrollController.position.pixels >=
            _scrollController.position.maxScrollExtent - 80 &&
        !_loading &&
        !_loadingMore &&
        _hasMore &&
        _results.isNotEmpty) {
      _search(more: true);
    }
  }

  Future<void> _search({bool more = false}) async {
    final query = _query.trim();
    if (query.isEmpty) return;
    if (more && (_loadingMore || !_hasMore)) return;
    if (!more) {
      setState(() {
        _loading = true;
        _error = null;
        _hasMore = true;
      });
    } else {
      setState(() => _loadingMore = true);
    }
    try {
      final last = _results.isEmpty ? null : _results.last;
      final page = await ref
          .read(chatRepositoryProvider)
          .searchMessages(
            query: query,
            beforeTs: more ? last?.timestamp.toInt() : null,
            beforeId: more ? last?.messageId : null,
            limit: 50,
          );
      if (mounted) {
        setState(() {
          _results = more ? [..._results, ...page] : page;
          _hasMore = page.length >= 50;
          _loading = false;
          _loadingMore = false;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _error = e.toString();
          _loading = false;
          _loadingMore = false;
        });
      }
    }
  }

  String _titleFor(SearchMessageDto item) {
    final key = '${item.isGroup ? 1 : 0}:${item.peerId}';
    return _titles[key] ?? 'ID ${item.peerId}';
  }

  Future<void> _openResult(SearchMessageDto item) async {
    await Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => ChatScreen(
          peerId: item.peerId,
          peerName: _titleFor(item),
          isGroup: item.isGroup,
          avatarPath: null,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('搜索消息'))),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.all(12),
            child: TextField(
              controller: _controller,
              decoration: InputDecoration(
                hintText: context.tr('输入关键字搜索本地消息...'),
                prefixIcon: const Icon(Icons.search),
                suffixIcon: IconButton(
                  icon: const Icon(Icons.clear),
                  onPressed: () {
                    _controller.clear();
                    setState(() {
                      _query = '';
                      _results = [];
                      _error = null;
                      _hasMore = true;
                    });
                  },
                ),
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
                ? Center(child: Text(_error!, textAlign: TextAlign.center))
                : _query.trim().isEmpty
                ? Center(child: Text(context.tr('输入关键字开始搜索')))
                : _results.isEmpty && !_loading
                ? Center(child: Text(context.tr('未找到匹配消息')))
                : ListView.builder(
                    controller: _scrollController,
                    itemCount: _results.length + (_loadingMore ? 1 : 0),
                    itemBuilder: (context, index) {
                      if (index >= _results.length) {
                        return const Padding(
                          padding: EdgeInsets.all(16),
                          child: Center(child: CircularProgressIndicator()),
                        );
                      }
                      final item = _results[index];
                      final time = DateFormat('yyyy-MM-dd HH:mm').format(
                        DateTime.fromMillisecondsSinceEpoch(
                          item.timestamp.toInt(),
                        ),
                      );
                      return ListTile(
                        leading: AvatarWidget(
                          label: _titleFor(item),
                          radius: 18,
                        ),
                        title: Text(
                          _titleFor(item),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        subtitle: Text(
                          item.message,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                        ),
                        trailing: Text(
                          time,
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                        onTap: () => _openResult(item),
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
    _scrollController.dispose();
    super.dispose();
  }
}
