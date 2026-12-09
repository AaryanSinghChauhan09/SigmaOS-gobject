//! GObject-style type system model.
//!
//! Faithful to the GObject contract: a registry of GTypes with parent
//! chains, interface lists, named signals, and GParamSpec-validated
//! properties. Pure data model — no GObject C internals.

use std::collections::{BTreeMap, BTreeSet};

/// Fundamental GType classes (G_TYPE_FUNDAMENTAL shifted).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fundamental {
    Invalid,
    None,
    Interface,
    Char,
    Uchar,
    Boolean,
    Int,
    UInt,
    Long,
    ULong,
    Int64,
    UInt64,
    Enum,
    Flags,
    Float,
    Double,
    String,
    Pointer,
    Boxed,
    Param,
    Object,
    Variant,
}

impl Fundamental {
    pub fn from_name(s: &str) -> Option<Self> {
        Some(match s {
            "G_TYPE_INVALID" => Self::Invalid,
            "G_TYPE_NONE" => Self::None,
            "G_TYPE_INTERFACE" => Self::Interface,
            "G_TYPE_CHAR" => Self::Char,
            "G_TYPE_UCHAR" => Self::Uchar,
            "G_TYPE_BOOLEAN" => Self::Boolean,
            "G_TYPE_INT" => Self::Int,
            "G_TYPE_UINT" => Self::UInt,
            "G_TYPE_LONG" => Self::Long,
            "G_TYPE_ULONG" => Self::ULong,
            "G_TYPE_INT64" => Self::Int64,
            "G_TYPE_UINT64" => Self::UInt64,
            "G_TYPE_ENUM" => Self::Enum,
            "G_TYPE_FLAGS" => Self::Flags,
            "G_TYPE_FLOAT" => Self::Float,
            "G_TYPE_DOUBLE" => Self::Double,
            "G_TYPE_STRING" => Self::String,
            "G_TYPE_POINTER" => Self::Pointer,
            "G_TYPE_BOXED" => Self::Boxed,
            "G_TYPE_PARAM" => Self::Param,
            "G_TYPE_OBJECT" => Self::Object,
            "G_TYPE_VARIANT" => Self::Variant,
            _ => return None,
        })
    }
}

/// A registered type. `id` is a synthetic index like GType's guint.
#[derive(Debug, Clone)]
pub struct TypeInfo {
    pub id: u32,
    pub name: String,
    /// Parent type id, or None for fundamentals.
    pub parent: Option<u32>,
    pub fundamental: Fundamental,
    /// Interfaces this type conforms to.
    pub interfaces: BTreeSet<u32>,
    /// Signals: name -> flags/arity metadata.
    pub signals: BTreeMap<String, SignalInfo>,
    /// Property specs: name -> spec.
    pub properties: BTreeMap<String, ParamSpec>,
    /// Instance values for live objects keyed by object id.
    pub instances: BTreeMap<u64, BTreeMap<String, PropertyValue>>,
}

/// Signal metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct SignalInfo {
    pub flags: SignalFlags,
    /// Number of handler parameters.
    pub n_params: usize,
    /// Detail type name if run-last/detail-qualified.
    pub detail: Option<String>,
}

/// g_signal flags (subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SignalFlags {
    pub run_first: bool,
    pub run_last: bool,
    pub no_recurse: bool,
    pub detailed: bool,
    pub action: bool,
    pub no_hooks: bool,
}

/// Property value types.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    String(String),
    Enum(&'static str),
    Flags(u64),
    Object(u64),
    None,
}

/// GParamSpec-style property specification.
#[derive(Debug, Clone)]
pub struct ParamSpec {
    pub name: String,
    pub nick: String,
    pub blurb: String,
    /// GParamSpecValueType classification.
    pub kind: SpecKind,
    /// Minimum / maximum for numeric specs.
    pub min: Option<i64>,
    pub max: Option<i64>,
    /// Default value serialized.
    pub default: PropertyValue,
    pub readable: bool,
    pub writable: bool,
    pub construct: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecKind {
    Boolean,
    Int,
    UInt,
    Long,
    ULong,
    Int64,
    UInt64,
    Enum,
    Flags,
    Float,
    Double,
    String,
    Object,
    Boxed,
    Pointer,
}

impl ParamSpec {
    /// Validate a value against this spec (g_param_value_validate analog).
    pub fn validate(&self, v: &PropertyValue) -> Result<PropertyValue, SpecError> {
        let checked = match (&self.kind, v) {
            (SpecKind::Boolean, PropertyValue::Bool(b)) => PropertyValue::Bool(*b),
            (SpecKind::Int | SpecKind::Long | SpecKind::Int64, PropertyValue::Int(i)) => {
                check_range(*i, self.min, self.max)?;
                PropertyValue::Int(*i)
            }
            (SpecKind::UInt | SpecKind::ULong | SpecKind::UInt64, PropertyValue::UInt(u)) => {
                let i = *u as i64;
                check_range(i, self.min, self.max)?;
                PropertyValue::UInt(*u)
            }
            (SpecKind::Float | SpecKind::Double, PropertyValue::Float(f)) => {
                PropertyValue::Float(*f)
            }
            (SpecKind::String, PropertyValue::String(s)) => PropertyValue::String(s.clone()),
            (SpecKind::Enum, PropertyValue::Enum(e)) => PropertyValue::Enum(e),
            (SpecKind::Flags, PropertyValue::Flags(u)) => PropertyValue::Flags(*u),
            (SpecKind::Object, PropertyValue::Object(id)) => PropertyValue::Object(*id),
            (SpecKind::Boxed | SpecKind::Pointer, _) => v.clone(),
            _ => return Err(SpecError::WrongType),
        };
        Ok(checked)
    }

    /// g_param_value_set_default analog.
    pub fn default_value(&self) -> PropertyValue {
        self.default.clone()
    }
}

fn check_range(v: i64, min: Option<i64>, max: Option<i64>) -> Result<(), SpecError> {
    if let Some(mn) = min {
        if v < mn {
            return Err(SpecError::BelowMin { min: mn });
        }
    }
    if let Some(mx) = max {
        if v > mx {
            return Err(SpecError::AboveMax { max: mx });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpecError {
    WrongType,
    BelowMin { min: i64 },
    AboveMax { max: i64 },
}

/// Type registry — the GType hash table analog.
#[derive(Debug, Default)]
pub struct TypeRegistry {
    types: BTreeMap<u32, TypeInfo>,
    by_name: BTreeMap<String, u32>,
    next_id: u32,
}

impl TypeRegistry {
    pub fn new() -> Self {
        let mut r = Self::default();
        for f in [
            Fundamental::Object,
            Fundamental::Interface,
            Fundamental::String,
            Fundamental::Boolean,
            Fundamental::Int,
            Fundamental::UInt,
            Fundamental::Enum,
            Fundamental::Flags,
            Fundamental::Float,
            Fundamental::Double,
            Fundamental::Boxed,
            Fundamental::Pointer,
        ] {
            r.register_fundamental(f);
        }
        r
    }

    fn register_fundamental(&mut self, f: Fundamental) {
        let id = self.next_id;
        self.next_id += 1;
        let name = format!("{:?}", f).to_uppercase().replace("NONE_", "NONE");
        let name = match f {
            Fundamental::Object => "GObject".to_string(),
            Fundamental::Interface => "GInterface".to_string(),
            _ => format!("G_TYPE_{name}"),
        };
        self.types.insert(
            id,
            TypeInfo {
                id,
                name: name.clone(),
                parent: None,
                fundamental: f,
                interfaces: BTreeSet::new(),
                signals: BTreeMap::new(),
                properties: BTreeMap::new(),
                instances: BTreeMap::new(),
            },
        );
        self.by_name.insert(name, id);
    }

    /// g_type_register_static analog: derive a new type.
    pub fn register(
        &mut self,
        name: &str,
        parent: u32,
        fundamental: Fundamental,
    ) -> Result<u32, RegError> {
        if self.by_name.contains_key(name) {
            return Err(RegError::Duplicate(name.to_string()));
        }
        if !self.types.contains_key(&parent) {
            return Err(RegError::UnknownParent(parent));
        }
        // derived types must share fundamental class family
        let pid = self.types[&parent].fundamental;
        if !fundamental_compatible(pid, fundamental) {
            return Err(RegError::BadFundamental {
                parent: pid,
                child: fundamental,
            });
        }
        let id = self.next_id;
        self.next_id += 1;
        self.types.insert(
            id,
            TypeInfo {
                id,
                name: name.to_string(),
                parent: Some(parent),
                fundamental,
                interfaces: BTreeSet::new(),
                signals: BTreeMap::new(),
                properties: BTreeMap::new(),
                instances: BTreeMap::new(),
            },
        );
        self.by_name.insert(name.to_string(), id);
        Ok(id)
    }

    /// g_type_add_interface_static analog.
    pub fn add_interface(&mut self, ty: u32, iface: u32) -> Result<(), RegError> {
        if ty == iface {
            return Err(RegError::SelfInterface);
        }
        if !self.types.contains_key(&ty) || !self.types.contains_key(&iface) {
            return Err(RegError::UnknownType);
        }
        if self.types[&iface].fundamental != Fundamental::Interface {
            return Err(RegError::NotInterface(iface));
        }
        self.types.get_mut(&ty).unwrap().interfaces.insert(iface);
        Ok(())
    }

    pub fn type_by_name(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }
    pub fn info(&self, id: u32) -> Option<&TypeInfo> {
        self.types.get(&id)
    }

    /// g_type_is_a analog: walk parent chain.
    pub fn is_a(&self, ty: u32, ancestor: u32) -> bool {
        let mut cur = Some(ty);
        while let Some(id) = cur {
            if id == ancestor {
                return true;
            }
            cur = self.types.get(&id).and_then(|t| t.parent);
        }
        false
    }

    /// Does `ty` conform to interface `iface` (direct or via parent)?
    pub fn conforms_to(&self, ty: u32, iface: u32) -> bool {
        let mut cur = Some(ty);
        while let Some(id) = cur {
            if let Some(t) = self.types.get(&id) {
                if t.interfaces.contains(&iface) {
                    return true;
                }
                cur = t.parent;
            } else {
                return false;
            }
        }
        false
    }

    /// Register a signal on a type.
    pub fn add_signal(
        &mut self,
        ty: u32,
        name: &str,
        flags: SignalFlags,
        n_params: usize,
    ) -> Result<(), RegError> {
        let t = self.types.get_mut(&ty).ok_or(RegError::UnknownType)?;
        if t.signals.contains_key(name) {
            return Err(RegError::DuplicateSignal(name.to_string()));
        }
        t.signals.insert(
            name.to_string(),
            SignalInfo {
                flags,
                n_params,
                detail: None,
            },
        );
        Ok(())
    }

    /// Register a property spec on a type.
    pub fn add_property(&mut self, ty: u32, spec: ParamSpec) -> Result<(), RegError> {
        let t = self.types.get_mut(&ty).ok_or(RegError::UnknownType)?;
        if t.properties.contains_key(&spec.name) {
            return Err(RegError::DuplicateProperty(spec.name.clone()));
        }
        t.properties.insert(spec.name.clone(), spec);
        Ok(())
    }

    /// Instantiate an object of type `ty`; returns object id.
    pub fn instantiate(&mut self, ty: u32) -> Result<u64, RegError> {
        if !self.types.contains_key(&ty) {
            return Err(RegError::UnknownType);
        }
        // collect specs from type + ancestors, child overrides parent
        let mut props: BTreeMap<String, PropertyValue> = BTreeMap::new();
        let mut chain = Vec::new();
        let mut cur = Some(ty);
        while let Some(id) = cur {
            chain.push(id);
            cur = self.types.get(&id).and_then(|t| t.parent);
        }
        for id in chain.into_iter().rev() {
            if let Some(t) = self.types.get(&id) {
                for (name, spec) in &t.properties {
                    props.insert(name.clone(), spec.default_value());
                }
            }
        }
        let obj_id = self.next_obj_id();
        self.types
            .get_mut(&ty)
            .unwrap()
            .instances
            .insert(obj_id, props);
        Ok(obj_id)
    }

    fn next_obj_id(&self) -> u64 {
        self.types
            .values()
            .flat_map(|t| t.instances.keys())
            .max()
            .map(|m| m + 1)
            .unwrap_or(1)
    }

    /// g_object_set analog: validate + store a property on an instance.
    pub fn set_property(
        &mut self,
        obj: u64,
        ty: u32,
        name: &str,
        value: PropertyValue,
    ) -> Result<(), SetError> {
        self.types.get(&ty).ok_or(SetError::UnknownType)?;
        // find spec: check ancestors too
        let mut cur = Some(ty);
        let spec = loop {
            match cur {
                Some(id) => {
                    let tt = self.types.get(&id).unwrap();
                    if let Some(s) = tt.properties.get(name) {
                        break Some(s.clone());
                    }
                    cur = tt.parent;
                }
                None => break None,
            }
        };
        let spec = spec.ok_or(SetError::UnknownProperty(name.to_string()))?;
        if !spec.writable {
            return Err(SetError::NotWritable(name.to_string()));
        }
        let checked = spec.validate(&value).map_err(SetError::Invalid)?;
        let inst = self
            .types
            .get_mut(&ty)
            .and_then(|t| t.instances.get_mut(&obj))
            .ok_or(SetError::UnknownInstance(obj))?;
        inst.insert(name.to_string(), checked);
        Ok(())
    }

    /// g_object_get analog.
    pub fn get_property(&self, obj: u64, ty: u32, name: &str) -> Result<PropertyValue, SetError> {
        let inst = self
            .types
            .get(&ty)
            .and_then(|t| t.instances.get(&obj))
            .ok_or(SetError::UnknownInstance(obj))?;
        inst.get(name)
            .cloned()
            .ok_or(SetError::UnknownProperty(name.to_string()))
    }

    /// g_signal_emit_count analog: count connected handlers is N/A;
    /// here we record emissions for testing.
    pub fn emit_signal(&self, ty: u32, name: &str) -> Result<usize, SetError> {
        let t = self.types.get(&ty).ok_or(SetError::UnknownType)?;
        let sig = t
            .signals
            .get(name)
            .ok_or(SetError::UnknownSignal(name.to_string()))?;
        Ok(sig.n_params)
    }
}

fn fundamental_compatible(parent: Fundamental, child: Fundamental) -> bool {
    // Derived types keep the parent's fundamental class; enums/flags derive
    // from G_TYPE_ENUM/G_TYPE_FLAGS, objects from G_TYPE_OBJECT, etc.
    parent == child
        || (parent == Fundamental::Enum && child == Fundamental::Enum)
        || (parent == Fundamental::Flags && child == Fundamental::Flags)
}

#[derive(Debug, Clone, PartialEq)]
pub enum RegError {
    Duplicate(String),
    UnknownParent(u32),
    UnknownType,
    BadFundamental {
        parent: Fundamental,
        child: Fundamental,
    },
    SelfInterface,
    NotInterface(u32),
    DuplicateSignal(String),
    DuplicateProperty(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SetError {
    UnknownType,
    UnknownInstance(u64),
    UnknownProperty(String),
    NotWritable(String),
    UnknownSignal(String),
    Invalid(SpecError),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> (TypeRegistry, u32, u32) {
        let mut r = TypeRegistry::new();
        let gobj = r.type_by_name("GObject").unwrap();
        let widget = r.register("GtkWidget", gobj, Fundamental::Object).unwrap();
        (r, gobj, widget)
    }

    #[test]
    fn registers_and_is_a() {
        let (mut r, _, widget) = registry();
        let button = r
            .register("GtkButton", widget, Fundamental::Object)
            .unwrap();
        assert!(r.is_a(button, widget));
        assert!(r.is_a(button, r.type_by_name("GObject").unwrap()));
        assert!(!r.is_a(widget, button));
    }

    #[test]
    fn rejects_bad_registration() {
        let (mut r, _, widget) = registry();
        assert!(matches!(
            r.register("GtkWidget", widget, Fundamental::Object),
            Err(RegError::Duplicate(_))
        ));
        assert!(matches!(
            r.register("Bad", 9999, Fundamental::Object),
            Err(RegError::UnknownParent(9999))
        ));
        assert!(matches!(
            r.register("Bad2", widget, Fundamental::String),
            Err(RegError::BadFundamental { .. })
        ));
    }

    #[test]
    fn interfaces() {
        let (mut r, _, widget) = registry();
        let iface = r
            .register(
                "GtkCellEditable",
                r.type_by_name("GInterface").unwrap(),
                Fundamental::Interface,
            )
            .unwrap();
        r.add_interface(widget, iface).unwrap();
        assert!(r.conforms_to(widget, iface));
        // interfaces are inherited down the parent chain (g_type_conforms_to)
        let other = r
            .register("GtkButton", widget, Fundamental::Object)
            .unwrap();
        assert!(r.conforms_to(other, iface));
        let gobj = r.type_by_name("GObject").unwrap();
        assert!(!r.conforms_to(gobj, iface));
        assert!(matches!(
            r.add_interface(widget, widget),
            Err(RegError::SelfInterface)
        ));
    }

    #[test]
    fn property_validation() {
        let (mut r, _, widget) = registry();
        r.add_property(
            widget,
            ParamSpec {
                name: "opacity".into(),
                nick: "opacity".into(),
                blurb: String::new(),
                kind: SpecKind::Double,
                min: Some(0),
                max: Some(1),
                default: PropertyValue::Float(1.0),
                readable: true,
                writable: true,
                construct: false,
            },
        )
        .unwrap();
        let obj = r.instantiate(widget).unwrap();
        assert_eq!(
            r.get_property(obj, widget, "opacity").unwrap(),
            PropertyValue::Float(1.0)
        );
        r.set_property(obj, widget, "opacity", PropertyValue::Float(0.5))
            .unwrap();
        assert_eq!(
            r.get_property(obj, widget, "opacity").unwrap(),
            PropertyValue::Float(0.5)
        );
    }

    #[test]
    fn int_range_enforced() {
        let (mut r, _, widget) = registry();
        r.add_property(
            widget,
            ParamSpec {
                name: "width".into(),
                nick: "width".into(),
                blurb: String::new(),
                kind: SpecKind::Int,
                min: Some(0),
                max: Some(100),
                default: PropertyValue::Int(10),
                readable: true,
                writable: true,
                construct: false,
            },
        )
        .unwrap();
        let obj = r.instantiate(widget).unwrap();
        assert!(r
            .set_property(obj, widget, "width", PropertyValue::Int(50))
            .is_ok());
        assert!(matches!(
            r.set_property(obj, widget, "width", PropertyValue::Int(200)),
            Err(SetError::Invalid(SpecError::AboveMax { max: 100 }))
        ));
        assert!(matches!(
            r.set_property(obj, widget, "width", PropertyValue::Int(-1)),
            Err(SetError::Invalid(SpecError::BelowMin { min: 0 }))
        ));
        assert!(matches!(
            r.set_property(obj, widget, "width", PropertyValue::String("x".into())),
            Err(SetError::Invalid(SpecError::WrongType))
        ));
    }

    #[test]
    fn read_only_and_inheritance() {
        let (mut r, gobj, widget) = registry();
        r.add_property(
            gobj,
            ParamSpec {
                name: "name".into(),
                nick: "name".into(),
                blurb: String::new(),
                kind: SpecKind::String,
                min: None,
                max: None,
                default: PropertyValue::String(String::new()),
                readable: true,
                writable: false,
                construct: false,
            },
        )
        .unwrap();
        let obj = r.instantiate(widget).unwrap();
        // inherited spec visible on child type
        assert_eq!(
            r.get_property(obj, widget, "name").unwrap(),
            PropertyValue::String(String::new())
        );
        assert!(matches!(
            r.set_property(obj, widget, "name", PropertyValue::String("x".into())),
            Err(SetError::NotWritable(_))
        ));
        r.add_signal(
            widget,
            "clicked",
            SignalFlags {
                run_last: true,
                ..Default::default()
            },
            0,
        )
        .unwrap();
        assert_eq!(r.emit_signal(widget, "clicked").unwrap(), 0);
    }
}
