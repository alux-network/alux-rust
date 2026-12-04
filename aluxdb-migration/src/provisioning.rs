/// Brings a database's structure up to schema and row-shape terms, adding what is missing.
///
/// Provisioning never renames, drops, or rebuilds; a migration states those explicitly.
pub trait ProvisionAlg {
    /// Interprets the schema terms this context provisions.
    type Schemas;
    /// Represents a schema term.
    type Schema;
    /// Interprets the row-shape terms this context provisions.
    type Shapes;
    /// Represents a row-shape term.
    type Shape;
    /// Names a table the database holds.
    type Table;
    /// Explains why provisioning or observing failed.
    type Error;

    /// Projects the schema interpreter.
    fn schemas(&self) -> Self::Schemas;

    /// Projects the row-shape interpreter.
    fn shapes(&self) -> Self::Shapes;

    /// Creates the schema's missing tables, columns, and indexes.
    ///
    /// # Errors
    ///
    /// Returns the database's failure while provisioning.
    fn provision_schema(&mut self, schema: Self::Schema) -> Result<(), Self::Error>;

    /// Makes the shape's table hold every column the shape describes.
    ///
    /// # Errors
    ///
    /// Returns the database's failure while provisioning.
    fn provision_shape(&mut self, shape: Self::Shape) -> Result<(), Self::Error>;

    /// Lists the application tables the database already holds, for baseline evidence.
    ///
    /// # Errors
    ///
    /// Returns the database's failure while reading the database.
    fn provisioned_tables(&self) -> Result<Vec<Self::Table>, Self::Error>;
}
