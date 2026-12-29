use super::native::{Arguments, Object, Param, Result, byte_list};
use crate::interpreter::{interpreter::Interpreter, runtime_error::RuntimeError, value::Value};
use rusqlite::{
    CachedStatement, Connection, Error, MAIN_DB, OpenFlags,
    types::{Value as SqlValue, ValueRef},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

const MAX_INTEGER: f64 = 9_007_199_254_740_991.0;
const MAX_TIMEOUT: u32 = i32::MAX as u32;
const QUERY: &[Param] = &[("sql", None), ("params", Some(|| Value::list(Vec::new())))];

type Row = Vec<(String, Value)>;

struct Database(RefCell<Option<Connection>>);

enum Params {
    List(Vec<SqlValue>),
    Named(HashMap<String, SqlValue>),
}

enum Failure {
    Sql(Error),
    Usage(&'static str, String),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Sql(error)
    }
}

pub fn get_module() -> Value {
    Object::new()
        .field("__name__", Value::String("std:sqlite".to_string()))
        .method(
            "open",
            &[
                ("path", None),
                ("readonly", Some(|| Value::Bool(false))),
                ("timeout", Some(|| Value::Number(5000.0))),
            ],
            (),
            open,
        )
        .build(
            "sqlite",
            Some("This module stores data in SQLite databases, which are single files that need no server."),
        )
}

fn open(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let path = a.string(i)?;
    let access = if a.boolean(i)? {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE
    };
    let timeout = Duration::from_millis(a.integer(i, 0, MAX_TIMEOUT)?.into());
    let connection = Connection::open_with_flags(&path, access | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .and_then(|connection| {
            connection.busy_timeout(timeout)?;
            // SQLite only looks at the content of the file when it is read
            connection.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
            Ok(connection)
        })
        .map_err(|e| {
            let message = format!("Failed to open '{path}': {}.", describe(&e));
            i.raise_error("DatabaseError", &message, i.current_token())
        })?;

    let database = Rc::new(Database(RefCell::new(Some(connection))));
    let module = Object::new()
        .field("path", Value::String(path))
        .method("run", QUERY, database.clone(), run)
        .method("all", QUERY, database.clone(), |database, i, a| {
            let rows = query(database, i, a, usize::MAX)?;
            Ok(Value::list(rows.into_iter().map(to_dict).collect()))
        })
        .method("get", QUERY, database.clone(), |database, i, a| {
            let row = query(database, i, a, 1)?.pop();
            Ok(row.map_or(Value::Nil, to_dict))
        })
        .method("value", QUERY, database.clone(), |database, i, a| {
            let row = query(database, i, a, 1)?.pop();
            let first = row.and_then(|row| row.into_iter().next());
            Ok(first.map_or(Value::Nil, |(_, value)| value))
        })
        .method(
            "script",
            &[("sql", None)],
            database.clone(),
            |database, i, mut a| {
                let sql = a.string(i)?;
                database.batch(i, &sql)?;
                Ok(Value::Nil)
            },
        )
        .method(
            "transaction",
            &[("function", None)],
            database.clone(),
            transaction,
        )
        .method("close", &[], database, |database, _, _| {
            database.0.take();
            Ok(Value::Nil)
        });
    Ok(module.build("Database", Some("A connection to an SQLite database.")))
}

impl Database {
    fn with<T>(
        &self,
        i: &Interpreter,
        action: impl FnOnce(&Connection) -> Result<T, Failure>,
    ) -> Result<T> {
        let result = match self.0.borrow().as_ref() {
            Some(connection) => action(connection),
            None => Err(Failure::Usage(
                "DatabaseError",
                "The database is closed.".to_string(),
            )),
        };
        result.map_err(|failure| {
            let (class, message) = match failure {
                Failure::Sql(error) => ("DatabaseError", format!("{}.", describe(&error))),
                Failure::Usage(class, message) => (class, message),
            };
            i.raise_error(class, &message, i.current_token())
        })
    }

    fn batch(&self, i: &Interpreter, sql: &str) -> Result<()> {
        self.with(i, |connection| Ok(connection.execute_batch(sql)?))
    }
}

fn describe(error: &Error) -> String {
    match error {
        Error::SqlInputError { msg, .. } => msg.clone(),
        Error::MultipleStatement => {
            "Only one statement can be run at a time, use script() for more".to_string()
        }
        _ => error.to_string(),
    }
}

fn run(database: &Rc<Database>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let (sql, params) = (a.string(i)?, params(i, a.next())?);
    let (changes, id) = database.with(i, |connection| {
        let before = connection.total_changes();
        read_rows(connection, &sql, params, usize::MAX)?;
        // changes() keeps its value when a statement doesn't change rows
        let has_changed = connection.total_changes() != before;
        let changes = if has_changed { connection.changes() } else { 0 };
        Ok((changes, connection.last_insert_rowid()))
    })?;
    Ok(Object::new()
        .field("changes", Value::Number(changes as f64))
        .field("last_id", Value::Number(id as f64))
        .dict())
}

fn query(
    database: &Rc<Database>,
    i: &mut Interpreter,
    mut a: Arguments,
    limit: usize,
) -> Result<Vec<Row>> {
    let (sql, params) = (a.string(i)?, params(i, a.next())?);
    database.with(i, |connection| read_rows(connection, &sql, params, limit))
}

fn read_rows(
    connection: &Connection,
    sql: &str,
    params: Params,
    limit: usize,
) -> Result<Vec<Row>, Failure> {
    let mut statement = connection.prepare_cached(sql)?;
    bind(&mut statement, params)?;
    let names: Vec<_> = statement.column_names().map(str::to_string).collect();
    let mut rows = statement.raw_query();
    let mut result = Vec::new();
    while result.len() < limit {
        let Some(row) = rows.next()? else {
            break;
        };
        // a statement without columns, such as an UPDATE, gives no rows
        let values = names.iter().enumerate().map(|(index, name)| {
            let value = to_kyro(name, row.get_ref(index)?)?;
            Ok((name.clone(), value))
        });
        result.push(values.collect::<Result<_, Failure>>()?);
    }
    Ok(result)
}

fn bind(statement: &mut CachedStatement, params: Params) -> Result<(), Failure> {
    let count = statement.parameter_count();
    match params {
        Params::List(values) => {
            if values.len() != count {
                let message = format!(
                    "The SQL needs a list of length {count}, not {}.",
                    values.len()
                );
                return Err(Failure::Usage("ValueError", message));
            }
            for (index, value) in values.into_iter().enumerate() {
                statement.raw_bind_parameter(index + 1, value)?;
            }
        }
        Params::Named(values) => {
            for index in 1..=count {
                let name = statement.parameter_name(index).map(|name| &name[1..]);
                let Some(value) = name.and_then(|name| values.get(name)).cloned() else {
                    let message = match name {
                        Some(name) => format!("The parameter '{name}' has no value."),
                        None => "Use a list for parameters written as '?'.".to_string(),
                    };
                    return Err(Failure::Usage("ValueError", message));
                };
                statement.raw_bind_parameter(index, value)?;
            }
        }
    }
    Ok(())
}

fn params(i: &Interpreter, value: Value) -> Result<Params> {
    match value {
        Value::List(list) => {
            let values = list.borrow();
            let values: Result<_> = values.iter().map(|value| to_sql(i, value)).collect();
            Ok(Params::List(values?))
        }
        Value::Dict(dict) => {
            let dict = dict.borrow();
            let entry = |(name, value): (&String, &Value)| Ok((name.clone(), to_sql(i, value)?));
            Ok(Params::Named(
                dict.iter().map(entry).collect::<Result<_>>()?,
            ))
        }
        _ => {
            let message = "Argument 'params' must be a list or a dictionary.";
            Err(i.raise_error("TypeError", message, i.current_token()))
        }
    }
}

fn to_sql(i: &Interpreter, value: &Value) -> Result<SqlValue> {
    let bytes = match value {
        Value::Nil => return Ok(SqlValue::Null),
        Value::Bool(value) => return Ok(SqlValue::Integer((*value).into())),
        Value::Number(n) if n.fract() == 0.0 && n.abs() <= MAX_INTEGER => {
            return Ok(SqlValue::Integer(*n as i64));
        }
        Value::Number(n) => return Ok(SqlValue::Real(*n)),
        Value::String(text) => return Ok(SqlValue::Text(text.clone())),
        Value::List(list) => list
            .borrow()
            .iter()
            .map(|value| match value {
                Value::Number(n) if n.fract() == 0.0 && (0.0..=255.0).contains(n) => Some(*n as u8),
                _ => None,
            })
            .collect::<Option<Vec<_>>>(),
        _ => None,
    };
    bytes.map(SqlValue::Blob).ok_or_else(|| {
        let message = format!(
            "SQLite can't store {value}. Use a string, number, bool, nil or list of bytes."
        );
        i.raise_error("TypeError", &message, i.current_token())
    })
}

fn to_kyro(name: &str, value: ValueRef) -> Result<Value, Failure> {
    match value {
        ValueRef::Null => Ok(Value::Nil),
        ValueRef::Integer(n) if n.unsigned_abs() <= MAX_INTEGER as u64 => {
            Ok(Value::Number(n as f64))
        }
        ValueRef::Integer(n) => {
            let message = format!(
                "The number {n} in '{name}' is too large to be exact. Read it with CAST({name} AS TEXT)."
            );
            Err(Failure::Usage("ValueError", message))
        }
        ValueRef::Real(n) => Ok(Value::Number(n)),
        ValueRef::Text(text) => Ok(Value::String(String::from_utf8_lossy(text).into_owned())),
        ValueRef::Blob(bytes) => Ok(byte_list(bytes)),
    }
}

fn to_dict(row: Row) -> Value {
    Value::dict(row.into_iter().collect())
}

fn transaction(database: &Rc<Database>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let type_error = |i: &Interpreter, message: &str| -> RuntimeError {
        i.raise_error("TypeError", message, i.current_token())
    };
    let async_message = "The function given to transaction() can't be async.";
    let Value::Callable(function) = a.next() else {
        let message = "Argument to transaction() must be a function.";
        return Err(type_error(i, message));
    };
    if function.as_function().is_some_and(|f| f.proto.is_async) {
        return Err(type_error(i, async_message));
    }

    let (start, commit, cancel) = database.with(i, |connection| {
        Ok(if !connection.is_autocommit() {
            let cancel = "ROLLBACK TO kyro; RELEASE kyro";
            ("SAVEPOINT kyro", "RELEASE kyro", cancel)
        } else if connection.is_readonly(MAIN_DB)? {
            ("BEGIN", "COMMIT", "ROLLBACK")
        } else {
            ("BEGIN IMMEDIATE", "COMMIT", "ROLLBACK")
        })
    })?;
    database.batch(i, start)?;

    let result = function.call(i, Vec::new()).and_then(|value| {
        if let Value::Task(_) = value {
            return Err(type_error(i, async_message));
        }
        database.batch(i, commit)?;
        Ok(value)
    });
    if result.is_err() {
        // SQLite may have cancelled it already, so only the first error matters
        let _ = database.batch(i, cancel);
    }
    result
}
