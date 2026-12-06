package example.profile
@Composable
fun StatusEditor(text: String, onEdit: () -> Unit) {
    Surface(onClick = onEdit) { Text(text) }
}
