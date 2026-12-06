package example.profile
@Composable
fun ProfileScreen(state: ProfileState, onEdit: () -> Unit) {
    StatusEditor(state.title, onEdit)
}
