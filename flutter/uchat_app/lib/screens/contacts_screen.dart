import 'dart:convert';
import 'package:flutter/material.dart';
import '../src/rust/api/api.dart' as rust_api;
import '../models/message.dart';
import 'chat_screen.dart';
import 'login_screen.dart';

class ContactsScreen extends StatefulWidget {
  const ContactsScreen({super.key});

  @override
  State<ContactsScreen> createState() => _ContactsScreenState();
}

class _ContactsScreenState extends State<ContactsScreen> {
  List<ContactItem> _friends = [];
  List<ContactItem> _groups = [];
  bool _loading = true;
  String? _error;
  int _currentIndex = 0;

  @override
  void initState() {
    super.initState();
    _loadContacts();
  }

  Future<void> _loadContacts() async {
    setState(() {
      _loading = true;
      _error = null;
    });

    try {
      final contactsJson = await rust_api.getContacts();
      final contacts = jsonDecode(contactsJson) as Map<String, dynamic>;

      setState(() {
        _friends = (contacts['friends'] as List? ?? [])
            .map((f) => FriendInfo.fromJson(f))
            .toList();
        _groups = (contacts['groups'] as List? ?? [])
            .map((g) => GroupInfo.fromJson(g))
            .toList();
      });
    } catch (e) {
      setState(() => _error = e.toString());
    } finally {
      setState(() => _loading = false);
    }
  }

  Future<void> _refreshContacts() async {
    try {
      await rust_api.refreshContacts();
      await _loadContacts();
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('刷新失败: $e')),
        );
      }
    }
  }

  void _openChat(int peerId, String peerName, bool isGroup) {
    Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => ChatScreen(
          peerId: peerId,
          peerName: peerName,
          isGroup: isGroup,
        ),
      ),
    );
  }

  Future<void> _logout() async {
    try {
      await rust_api.logout();
    } catch (_) {}
    if (mounted) {
      Navigator.of(context).pushReplacement(
        MaterialPageRoute(builder: (_) => const LoginScreen()),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final items = _currentIndex == 0 ? _friends : _groups;

    return Scaffold(
      appBar: AppBar(
        title: Text(_currentIndex == 0 ? '好友' : '群组'),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: _refreshContacts,
            tooltip: '刷新',
          ),
          IconButton(
            icon: const Icon(Icons.logout),
            onPressed: _logout,
            tooltip: '退出登录',
          ),
        ],
      ),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : _error != null
              ? Center(
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Text(_error!, style: const TextStyle(color: Colors.red)),
                      const SizedBox(height: 16),
                      FilledButton(
                        onPressed: _loadContacts,
                        child: const Text('重试'),
                      ),
                    ],
                  ),
                )
              : items.isEmpty
                  ? Center(
                      child: Text(
                        _currentIndex == 0 ? '暂无好友' : '暂无群组',
                        style: Theme.of(context).textTheme.bodyLarge,
                      ),
                    )
                  : RefreshIndicator(
                      onRefresh: _refreshContacts,
                      child: ListView.builder(
                        itemCount: items.length,
                        itemBuilder: (context, index) {
                          final item = items[index];
                          return ListTile(
                            leading: CircleAvatar(
                              child: Text(
                                item.name.isNotEmpty ? item.name[0] : '?',
                              ),
                            ),
                            title: Text(item.name),
                            subtitle: Text('ID: ${item.id}'),
                            onTap: () => _openChat(item.id, item.name, _currentIndex == 1),
                          );
                        },
                      ),
                    ),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _currentIndex,
        onDestinationSelected: (index) {
          setState(() => _currentIndex = index);
        },
        destinations: const [
          NavigationDestination(
            icon: Icon(Icons.person),
            label: '好友',
          ),
          NavigationDestination(
            icon: Icon(Icons.group),
            label: '群组',
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton(
        onPressed: _showAddDialog,
        child: const Icon(Icons.add),
      ),
    );
  }

  void _showAddDialog() {
    final controller = TextEditingController();

    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(_currentIndex == 0 ? '添加好友' : '创建群组'),
        content: TextField(
          controller: controller,
          decoration: InputDecoration(
            labelText: _currentIndex == 0 ? '用户ID' : '群组名称',
            border: const OutlineInputBorder(),
          ),
          keyboardType: _currentIndex == 0 ? TextInputType.number : TextInputType.text,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () async {
              try {
                if (_currentIndex == 0) {
                  final userId = int.parse(controller.text);
                  await rust_api.addFriend(userId: userId);
                } else {
                  await rust_api.createGroup(
                    name: controller.text,
                    members: [],
                  );
                }
                if (context.mounted) {
                  Navigator.pop(context);
                  _refreshContacts();
                }
              } catch (e) {
                if (context.mounted) {
                  ScaffoldMessenger.of(context).showSnackBar(
                    SnackBar(content: Text('操作失败: $e')),
                  );
                }
              }
            },
            child: const Text('确定'),
          ),
        ],
      ),
    );
  }
}
