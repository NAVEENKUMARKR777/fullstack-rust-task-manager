import { NavLink, useNavigate } from "react-router-dom";
import { useAuth } from "../auth/AuthContext";

export function NavBar() {
  const { user, signOut } = useAuth();
  const navigate = useNavigate();

  const handleSignOut = () => {
    signOut();
    navigate("/login");
  };

  return (
    <header className="navbar">
      <span className="brand">Task Manager</span>
      {user && (
        <>
          <nav>
            {user.role === "admin" && <NavLink to="/admin">Admin</NavLink>}
            <NavLink to="/my-tasks">My tasks</NavLink>
          </nav>
          <div className="navbar-user">
            <span>
              {user.full_name} <span className={`badge role-${user.role}`}>{user.role}</span>
            </span>
            <button type="button" className="secondary" onClick={handleSignOut}>
              Sign out
            </button>
          </div>
        </>
      )}
    </header>
  );
}
